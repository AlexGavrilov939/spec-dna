# Commands

This page lets you look up each command of spec-dna, its options, its behavior and its exit codes. It is for the person who runs the commands or writes a script for them. [quickstart.md](quickstart.md) gives the steps in the sequence of a new project.

## Summary

| Command | Purpose | Section |
| --- | --- | --- |
| `init` | Examine the repository, ask up to 14 questions, write `spec-dna.toml`, the adapters and the harness | [init](#init) |
| `upgrade` | Move a project that pins 0.4.0 or later to the version of the binary, and move the pin | [upgrade](#upgrade) |
| `adopt` | Put the binding documents of a project into the layers that are always served, with a proof | [adopt](#adopt) |
| `adopt --system` | Find the parts of a repository and print the draft of a LikeC4 source for the system model | [adopt --system](#adopt---system) |
| `import` | Move a project of Spec Kit 1.4.1 or OpenSpec 2.0.0 into the layout of spec-dna, with a proof | [import](#import) |
| `check` | Run the controls of the gate | [check](#check) |
| `evidence run` | Run the tests, and stamp the reports of the run | [evidence](#evidence) |
| `evidence stamp` | Stamp the test reports with the hash of the code tree | [evidence](#evidence) |
| `system build` | Validate the LikeC4 model, and write its JSON export and its stamp | [system build](#system-build) |
| `context` | Print the sections that an agent needs, or search the documents | [context](#context) |
| `show` | Print a document, a section or a requirement | [show](#show) |
| `outline` | Print the definitions of a code file with their line ranges | [outline](#outline) |
| `new` | Write a document from a template, also the 3 documents of a change | [new](#new) |
| `refresh` | Write the pins of the roll-up documents (summaries, and `system` or `product` with `rests-on`), with a guard | [refresh](#refresh) |
| `next` | Print the checklist to the next gate of a change | [next](#next) |
| `approve` | Set the status of one artifact of a change and commit that file alone (for a person) | [approve](#approve) |
| `accept` | Write the acceptance record of a change, or print its brief | [accept](#accept) |
| `skill list`, `skill show` | Print the 11 skills of the workflow pack, or the text of one skill | [skill](#skill) |
| `finish` | Apply the delta of a change, check the evidence, delete the folder of the change | [finish](#finish) |
| `status` | Print each change, its class, its stage and its next gate | [status](#status) |
| `classify` | Print the proposal of the class of a change, its moment and its reasons | [classify](#classify) |
| `log` | Print the finished changes | [log](#log) |
| `stats --sdlc` | Print the indicators of the playbook | [stats](#stats) |
| `stats --order` | Print how ordered the corpus is | [stats --order](#stats---order) |
| `layer add`, `layer list` | Add a layer to the configuration, or list the layers | [layer](#layer) |
| `mv`, `history`, `index` | Move a document, move history sections, generate an index | [mv](#mv), [history](#history), [index](#index) |
| `transcript` | Count the tokens and the reads of an agent transcript | [transcript](#transcript) |
| `hook` | The hooks that a coding agent runs | [hook](#hook) |
| `eval run` | Run the evals with a headless agent | [eval](#eval) |
| `eval pack`, `eval verdict`, `eval records` | Print the sum of the built-in eval pack, judge the results of runs, print the records of a result | [eval](#eval) |

```sh
# detection, up to 14 questions, a preview, then spec-dna.toml, the adapters and the harness
spec-dna init
# the preview only (also --non-interactive, --answers <file>, --reconfigure)
spec-dna init --dry-run
# the diff of the move from 0.5 to 0.6; writes nothing
spec-dna upgrade --dry-run --pin-file ../spec-dna-pin.toml
# write the move, then commit it as one change
spec-dna upgrade --pin-file ../spec-dna-pin.toml
# the candidates for binding rules and top files; writes nothing
spec-dna adopt --dry-run
# the plan, the proof and the moves of the answers file
spec-dna adopt --answers ../adopt.toml
# the plan and the proof of the move from Spec Kit; writes nothing (also openspec)
spec-dna import speckit --dry-run
spec-dna import openspec --skip-open   # the move from OpenSpec, with no open change
spec-dna new decision pump-choice   # a new document from the template of its type
spec-dna new intent sensor-timeout --template prd   # the first document of a change
spec-dna next sensor-timeout        # the checklist to the next gate of a change
# a person: set the status of the intent and commit that file alone
spec-dna approve sensor-timeout intent
# the brief for the acceptor: the acceptor runs this command, so the builder pastes nothing
spec-dna accept sensor-timeout --brief
# the acceptor: write the skeleton of acceptance.toml
spec-dna accept sensor-timeout --session "$ID"
spec-dna skill list                 # the 11 skills, their kind, stage, state and default
spec-dna skill show write-plan      # the text of a skill, also if the skill is off
# the diff of the finish of a change, and nothing written
spec-dna finish sensor-timeout --dry-run
spec-dna finish sensor-timeout      # apply the delta, delete the folder, stage the paths
spec-dna status                     # each change, its class, its stage and its next gate
spec-dna status --group operations  # the changes of a group of areas
# the proposal of the class of a change, with its reasons
spec-dna classify sensor-timeout
spec-dna classify --json            # the proposal of each change of the diff, as JSON
spec-dna classify --base M^1 --head M  # a merged pull request, from its merge commit M
# the finished and the closed changes, from the history of git
spec-dna log
spec-dna log --since v0.6.0         # only the changes that finished after a revision
spec-dna stats --sdlc               # the indicators of the playbook, from git and the files
spec-dna stats --sdlc --group operations   # the same for the changes of a group of areas
spec-dna stats --order --list       # how ordered the corpus is, with each item
# a new layer in spec-dna.toml
spec-dna layer add interfaces --types interface --moved-from intent
spec-dna layer list                 # each layer, its level and its documents
spec-dna context src/valves.rs      # the sections that cite a code file
# the same, with no document of an area outside the group
spec-dna context src/valves.rs --group operations
spec-dna check                      # new diagnostics against HEAD; exit 1 on a new error
spec-dna check --base origin/master # in CI: new diagnostics against the merge base
spec-dna check --all                # every diagnostic
spec-dna check --lint               # also list each prose lint warning (any profile)
spec-dna check --staged             # check the git index, as a pre-commit hook does
# in CI after the tests: also read the stamped test reports
spec-dna check --reports --base origin/master
spec-dna evidence run -- pytest -q  # run the tests, and stamp the reports of the run
# after the tests: write <report>.stamp for each test report
spec-dna evidence stamp
# validate the LikeC4 model, and write the export and its stamp
spec-dna system build
spec-dna context requirements/valves/closing --path src/valves.rs
spec-dna context requirements/valves/closing --query "close a valve after a sensor timeout"
spec-dna show requirements/valves/closing#sensor-timeout
# the definitions of a code file with their line ranges
spec-dna outline src/valves.rs
# the summary of requirements/valves/, with the pins of its requirements
spec-dna new summary valves
# write the pins again, after the text of the summary changed
spec-dna refresh summaries/valves
# the same, with the claim that the text still holds
spec-dna refresh summaries/valves --holds
spec-dna refresh --all                       # each roll-up document that has a finding
# the old id becomes an alias
spec-dna mv requirements/valves/closing requirements/valves/shutoff
spec-dna mv requirements/valves/closing#sensor-timeout requirements/sensors/timeouts
# several keys
spec-dna mv requirements/valves/closing#flush requirements/valves/closing#sensor-timeout requirements/sensors/timeouts
# a whole section into a new document
spec-dna mv requirements/valves/closing#drip requirements/valves/drip-lines
# a section of a procedure into a new procedure
spec-dna mv procedures/deploy#rollback procedures/rollback --type procedure
# the amendment and history sections into a research document
spec-dna history decisions/cache docs/history/cache.md
# a generated index in place of a hand-kept list
spec-dna index docs/incidents --replace
# a stub at the old path for tools that read by path
spec-dna mv procedures/old procedures/new --stub
# the evals, their runs and the estimate; no process starts
spec-dna eval run --dry-run
# run each eval with a headless agent; exit 1 below min-pass-rate
spec-dna eval run
# one eval, one run, and a result file
spec-dna eval run example --runs 1 --out evals/results
# a Claude Code session
spec-dna transcript ~/.claude/projects/<project> --expect requirements/valves/closing
# a hook of a coding agent
spec-dna hook context-meter --levels 300000,600000 --subagent 250000
spec-dna hook fanout-cap --cap 10   # a hook of a coding agent
# a hook of a coding agent: ask before an edit of a test file
spec-dna hook protect-tests --mode fix-branches --test '**/tests/**'
# a hook of a coding agent: deny an approval by the agent
spec-dna hook protect-approvals --intent docs/intent
# commands and options (-h); --version (-V) prints the version
spec-dna --help
spec-dna mv --help                  # the help of one command
```

Each command accepts `--json`. spec-dna reads the documents with local `git` commands, and it makes no network call. Only `eval run` and `system build` start a program that can use the network: `claude`, the agent of the Claude Code adapter, and the program that runs LikeC4 (`npx` by default, which loads LikeC4).

A target is a document id, an alias such as `ADR-12`, `<id>#<anchor or key>`, or a repository path.

## init

```text
spec-dna init [--non-interactive | --answers <file>] [--reconfigure] [--dry-run] [--root <dir>] [--approver <e-mail>]
```

`init` examines the repository and finds these items:

- the document roots and their types, the ids, the requirement keys and the statuses;
- the languages of the headings;
- the vendored, generated and large reference directories;
- the budgets, the stack, the tests, the agent files, CI, the hooks and the default branch.

Then `init` asks at most 14 questions, with the found values as defaults. Questions 12 to 14 set the harness and the evals. It shows how it applied each answer, the full `spec-dna.toml`, and the diff of each file that it will create or change. It writes them after you confirm.

`--dry-run` shows this preview only. Without a terminal, `init` uses the defaults. `init` never edits a document. [init.md](init.md) gives the details.

Before it reads the configuration, asks a question or reads an answer file, `init` checks each file that it can write, for each profile and each answer, and each folder in the path of these files: `spec-dna.toml`, `AGENTS.md`, `CLAUDE.md`, the agent files `.claude/agents/*.md` (also `model-team.md`), the skill files `.claude/skills/*/SKILL.md`, `.claude/settings.json`, `REVIEW.md`, `.github/workflows/spec-dna.yml`, `.github/workflows/agent-evals.yml`, `.pre-commit-config.yaml`, `.husky/pre-commit` and the starter files of the evals (`evals/` or `.spec-dna/evals/`). If one of them is, or goes through, a symbolic link, `init` names the link, asks no question, writes nothing and exits with code 1 ([Writes and symbolic links](#writes-and-symbolic-links)). This is true also for a link that points outside the repository, for a link that points to nothing, and with `--dry-run`, `--json`, `--non-interactive`, `--answers` and `--reconfigure`. The check does not wait for the answers, so a link at `REVIEW.md` stops `init` also when the answers do not write that file.

The same check stops `init` with exit code 1 if one of these files, or an agent file or skill file of the project, exists and is not valid UTF-8 or cannot be read. The message names each such file, and `init` asks and writes nothing.

`--approver <e-mail>` gives an approver for `[change] approvers`. The flag can repeat, and `--approver=<e-mail>` is the same. A new configuration and `--reconfigure` read it. The e-mail of an agent or a bot, such as `noreply@anthropic.com`, gives exit code 2 and writes nothing. The answers key `approvers` has the same effect. Without a flag, an answer or a person to list, `init` writes `approval = "base"` and a note ([init.md](init.md#the-approvers)).

With a change policy other than `none`, the preview has a note with the `CODEOWNERS` line for the specs. `--json` has the field `codeowners`. `init` never writes the `CODEOWNERS` file.

`init` writes these adapters:

- one line of 400 bytes or fewer in `AGENTS.md`. In `standard` and `strict`, `init` writes it by default, also next to a `CLAUDE.md`. In `lite`, it writes it if the file exists or if neither file exists. In `standard` and `strict`, the line names the search `context --query`, the read of a rule marked `not the text` with `spec-dna show <id>`, `spec-dna skill show <name>` and a short form of the approval rule. In `lite`, it names the 5 disciplines, `spec-dna skill show <name>` and the whole approval rule ([agents.md](agents.md#instruction-files));
- one line in `CLAUDE.md`, unless `CLAUDE.md` imports such an `AGENTS.md`;
- the skill `.claude/skills/spec-dna/SKILL.md` of the Claude Code adapter;
- with the answer `agents-skills` (`standard` and `strict` only), these items:
  - the key `[harness] agents-skills = true`;
  - the copy `.agents/skills/spec-dna/SKILL.md`;
  - a copy of each skill of the harness in `.agents/skills/`. Codex and Gemini CLI read this folder.

  `init` does not choose this answer by default ([agents.md](agents.md#the-limit-of-the-duplicate-test)).

The line never imports another file. Each adapter has the version of its generator and a hash. `check` reports a manual edit or an old version. A second run of `init` updates the adapters. It also replaces the multi-line blocks that earlier versions wrote.

Questions 12 and 13 set the [agent harness](harness.md). The default level is `lean`. `init` writes the harness for the Claude Code adapter:

- agent files;
- the skills of the workflow pack;
- `REVIEW.md`;
- a model-team line in `CLAUDE.md`;
- a merge into `.claude/settings.json`.

Question 14 sets the evals ([evals.md](evals.md)). The answer `skeleton` writes the table `[evals]`, `evals/check.sh` and an example eval. For the CI answer `github`, it also writes the workflow `.github/workflows/agent-evals.yml`. It starts no run. A new project gets `skeleton`. An upgraded project keeps `none`.

If `spec-dna.toml` exists, `init` updates the adapters, and the harness files if the file has a `[harness]` table. With `--reconfigure`, it asks the questions again. `init` and `init --reconfigure` do not run if the pin in `spec-dna.toml` is a different version. They write nothing and exit with code 3. For a pin from 0.4.0 up to the version of the binary, the message names `spec-dna upgrade`.

At the end, `init` prints the bytes that the adapters add to the prompt prefix of each agent request (`--json`: `prefix_bytes`, when `spec-dna.toml` already exists). It also prints the `git add` command for the files that it wrote.

## check

```text
spec-dna check [--base <rev>] [--all] [--lint] [--staged] [--reports]
```

`check` runs the controls of ADR 0001 on the working tree, or with `--staged` on the git index. With `--base`, the base is the merge base of `<rev>` and `HEAD`. Without `--base`, the base is `HEAD`.

- Without `--all`, `check` reports only the diagnostics that are new against the base.
- With `--all`, it uses the same base, but it reports each diagnostic and fails on any error.
- Without `--base`, `check` also reads the untracked documents that git does not ignore.
- With `--base`, it reads only tracked files, as CI does.
- `spec-dna.toml` can differ from its text in the base while the pin is the same in both. Then `check` reads the base with the configuration of the base. This holds with `--base`, with `--staged` and with no option. A finding that only the head configuration causes is new. Such a cause is, for example, a new `rolls-up` key or a rule that turns a group on. A head error that the base has only as a warning is new too, for example after a rule that raises it.
- When the pins differ, the head configuration reads the base, so an upgrade adds no new finding.
- When the configuration of the base does not parse, the head configuration reads the base, and `check` prints a note that says so. A commit that repairs the file passes the gate for the documents. The checks of the harness, the approvers, the evals and the skills read the configuration of the base. Thus they have no base in this case, and each of their findings is new ([the gate](diagnostics.md#the-gate)).
- With `--staged`, the head tree is the git index: the tree that the next commit records. `check` reads `spec-dna.toml`, the documents, the test files, the code and the harness files (SD501, SD502, SD504, SD505) from the index. Untracked files and edits that are not staged do not count. `--staged` works with `--base` and `--all`, and the base does not change. `check` stops with exit code 4 for an unmerged path in the index, and with exit code 3 if `spec-dna.toml` is not in the index.

- With `--reports`, `check` also reads the test reports from the disk, also when git ignores them ([Test reports](test-report.md)). This needs a `[evidence] reports` list that is not empty. It reports these items:
  - a missing, stale or unreadable report (SD613 to SD615);
  - a plain stamp that says that the report is older than the code tree (SD622, a warning);
  - a requirement whose tag binds to no passed test case (SD616 with `--all`, SD617 for a change that the diff finishes);
  - a requirement whose bound test case failed, as the error SD624 in `standard` and `strict`;
  - a tag with a weak bind (SD621, with `--all` and for a change that the diff finishes);
  - a tag above a group, which binds no case (SD623, a warning);
  - a test file with a full tag that no report names (SD626, a warning). In the diff mode, it is new where the diff touches the file;
  - a record of the new form whose `[[proof]]` count or hash differs from the cases that the tree binds now, for a record that the diff adds or changes (SD944, a warning);
  - a requirement of a finished change that passed fewer times than `[evidence] reliable-runs`, when `[evidence] reliable-for` covers the change (SD620).

  `check` reports SD624 with `--all`. In the diff mode, it reports SD624 where the diff adds or changes the requirement itself, or touches the test or the tag. A rule for the group `reports`, or for SD624, lowers the severity of SD624.

  For the bind of a Rust or Go tag, `check` reads the nearest `Cargo.toml` or `go.mod` ([Test reports](test-report.md#the-row-of-a-case)).

  `--reports` does not combine with `--staged` (exit code 2), because the hook of a commit needs no report. With no key, or with an empty list, `--reports` changes nothing. `--reports` is an option of `check` and `show`. The codes of the reports are off in `lite`.

The hook that `init` writes runs `spec-dna check --staged`. A commit records the index, so a check of the working tree can pass while the committed tree fails (SD101).

`check` reads the pin of the base. This also applies without `--base` and with `--staged`, where the base is `HEAD`. These rules apply:

- If the base pins a version from 0.4.0 to before 0.6.0, `check` plans the upgrade of the base tree in memory. The plan is the plan of `spec-dna upgrade` without `--layout`. Then `check` compares the head with that plan. It writes nothing to git. Thus the first pull request after an upgrade keeps the gate, and the 0.5 documents of the base give no new diagnostic. [The upgrade guide](guides/upgrade-0.5.md#open-the-first-pull-request) gives the steps.
- If the base pins a version before 0.4.0, `check` exits with code 3. The message says to move the base to 0.4.2 first.
- If `upgrade` cannot plan the base, `check` exits with code 3. The message names the base, its pin and the reason.
- SD503 does not apply if the base pins a version before 0.6.0. One pull request can hold the configuration and the documents. A later change of the configuration keeps SD503, also a change of the pin inside 0.6.

`check` also compares the requirements of the lifecycle base and the head. If a requirement of a `forever` layer changed and no file of the `intent` folder changed, it gives SD921. This check runs only with a `[change] policy` other than `none`, and only if git can name the lifecycle base.

With a `[change] policy` other than `none`, `check` finds the lifecycle base. This base is the merge base of `HEAD` and one of these:

- the value of `--base`;
- if there is no `--base`, `origin/HEAD`;
- if there is no `--base` and the repository has no `origin/HEAD`, the local branch that `[change] base` names.

Without `--base`, the base that decides which diagnostics are new stays `HEAD`. The lifecycle base is only for the change codes that compare the head with a base ([diagnostics.md](diagnostics.md#checks-of-the-change-lifecycle)). Their diagnostics are always new. With `--staged`, they diff the git index against the lifecycle base.

These rules apply to the lifecycle base:

- `--json` has the field `change_base`: the commit id of this base, or `null` if git cannot name it. With `none`, the field is not in the output, and `check` reads no second tree and no history for it.
- If there is no base, the text output prints this note on stderr:

  ```text
  note: no base for the change checks; pass --base <rev>, or run git remote set-head origin <branch>, or set [change] base
  ```

  Then `check` runs only the checks of one tree.
- The refs that `check` reads for this base are `origin/HEAD` and the branch of `[change] base`, in this order. It never guesses a local `main` or `master`.
  - `[change] base` can name a branch that does not exist, with no `origin/HEAD` in the repository. This is not an error, because a CI clone often has no local branch. The note is ``no base for the change checks: no origin/HEAD, and the branch `<b>` of [change] base does not exist; pass --base <rev>``.
  - The branch can exist but have no common history with `HEAD`. The note is ``no base for the change checks: the branch `<b>` of [change] base has no common history with HEAD; pass --base <rev>``.
- If the lifecycle base pins a version before 0.6.0, it counts as no lifecycle base. Git cannot give a diff from the planned base. `change_base` is `null`, and `check` runs the checks of one tree. The text output prints this note on stderr:

  ```text
  note: the base `main` pins `0.5.0`, before 0.6.0, so the change checks have no lifecycle base
  ```

  The note names the base: the value of `--base`, `HEAD`, or the first 12 characters of the merge base. With the policy `none`, `check` prints no note.
- A shallow clone can fail to find the merge base. Then `change_base` is `null`.
- With `--base` and an `origin/HEAD`, `check` also reads the merge base of `origin/HEAD` and `HEAD`. If the merge base of `--base` and `HEAD` is an older ancestor of it, the change checks and SD503 use the newer merge base. Then `change_base` is that commit. With the policy `none`, only SD503 uses the newer merge base, and no note prints. The text output prints this note on stderr:

  ```text
  note: `--base v0.7.0` is older than the merge base of HEAD and origin/HEAD (<12 characters>), so the change checks use that merge base: the commits between them are merged pull requests, and a squash merge keeps no approval commit
  ```

  The commits between the 2 bases are merged pull requests. A squash merge keeps no approval commit, so an older base gave SD910 (reason 4) for work that was approved. The document checks and the choice of the new diagnostics keep `--base`.

  `next`, `status`, `classify` and `finish` follow the same rule. `classify`, `next` and `status` print the same note on stdout, as the line `note: <text>`, and `--json` has it as an item of `notes`. `finish` prints no note. Only `origin/HEAD` starts this rule, not `[change] base`. `classify --head` follows no such rule ([A merged pull request](#a-merged-pull-request)). A repository with no `origin/HEAD` keeps the older base.
- `check` prints one note on stderr when both of these conditions are true:
  - SD935 reports an archive file that the diff adds;
  - the base and the commits of the branch have no folder record of the file (the message has the words "so no `finish` moved it").

  `check` prints this note also with `--json`, and the JSON text on stdout does not change. The note comes after the summary line and after the other notes:

  ```text
  note: 1 archive file(s) that the diff adds have no folder record in the base or in the commits of the branch, as after a squash merge or a merge commit; if their changes merged before, the base 3f2a9c1b7e0d is older than the default branch: pass --base <the tip of the default branch>, or run git remote set-head origin <branch>
  ```

  The number counts these archive files. The base is the first 12 characters of the lifecycle base. A squash merge or a merge commit hides the folder record from the first-parent line. A base that is older than the default branch does the same. This happens in a clone of a local checkout whose default branch is old.

  The note names the 2 fixes: `--base` with the tip of the default branch, and `git remote set-head origin <branch>`. `git remote set-head origin --auto` does not help there, because it reads the default branch of the source. The note counts the findings that this run reports, so `--all` counts the old ones too. It does not change a diagnostic, the exit code or the JSON of `--json`. Where SD935 is off, the note does not print. [Troubleshooting](troubleshooting.md#a-clone-reports-errors-in-spec-dnaaccepted) gives the steps.
- For a stacked pull request, pass the branch below it as `--base`. SD910 trusts `--base`.

`check` also runs SD906 where the diff deletes the folder of a change. This is the commit of `finish`, or a change that the branch added and deleted. SD906 reports each line of a tracked file that is no document and that has the full path of the deleted folder.

`check --json` lists each line. The plain output groups the lines of a code with more than 10 warnings into one count. `check --staged` reads the index. SD906 does not find a relative link in a file outside each root ([diagnostics.md](diagnostics.md#checks-of-the-change-lifecycle)).

The checks of one tree are SD905 (the delta part), SD912, SD914, SD919, SD920 (the absent decision), SD922, SD923, SD924 and SD925. They need no base. SD923 and SD924 skip an `approved` plan that a commit added when `spec-dna.toml` pinned a version before 0.7.0, with a note on stderr ([SD923](diagnostics.md#checks-of-the-change-lifecycle)). SD914 is an error only for a spec that the diff touches against the lifecycle base. Without that base, it is a warning.

Where the diff deletes the folder of a change, `check` can print 1 note on stderr about the local tip of the base. The reason for the note is that the test merge with that tip makes the record stale ([the record of merged work](diagnostics.md#the-record-of-merged-work)). The note ends with `fetch first; the fix of SD929 applies after the merge of the base`. `check` fetches nothing. The note changes no diagnostic, no exit code and no field of `--json`.

A change can remove or rename a path or an identifier that a document cites. Then `check` gives a warning that names the document (SD606, SD607). In an accepted decision, an amendment section that cites the new path or identifier clears these warnings.

The text output gives the errors first, then SD606 and SD607, then the other warnings. Each prose lint code (SD801 to SD805) gets one line with a count. Another warning code with more than 10 diagnostics also gets one line with a count. At the end, the output gives the fix of each listed code once.

`--lint` lists each prose lint warning. It also runs the lint in a profile that has it off (`lite`, `standard`), and it overrides a `lint = "off"` rule. `--lint` does not run the lint when `language` is not English. The findings are warnings, so they never fail the gate. Without `--all`, `--lint` lists the new findings only.

An accepted decision cannot change its locked text (SD405), so `check` gives no SD101 and no SD102 for a link or a reference there. After `finish` deletes an intent, such a link is dead. With `--all`, `check` prints one info line for each of these locked links, after the diagnostics and before the count line:

```text
docs/decisions/timer.md:8: info: the locked text links `../intent/dose/intent.md`, which no longer exists; add an amendment that names `../intent/dose/intent.md` and points to the change `dose` (finished in commit 9b446b2c2bf3 on 2026-11-16)
```

The line is not a diagnostic. It has no code, no severity and no rule. It is not in the counts, and it does not change the exit code. If the target was in the folder of an intent, the line names the change. It also names the commit that `log` gives for the change ("finished in" or "closed in").

The history can have no such commit (a shallow clone, or a deletion that is not committed yet). The line then says "the change `<slug>` (`spec-dna log` names its commit)". For another target, it says "the new place of the text, or the reason for its removal".

Add an amendment to the decision that names the target. An amendment section clears the line in these cases:

- A code span in the section, or a word of prose with a `/`, equals one of these:
  - the target as written (with no `#` fragment);
  - the id or the path of the place that is gone (from the root of the documents or of the repository, with or without `.md`).
- For a change folder, the slug of the change is in a code span.

A link to the target in the amendment gives SD102, because that text can change. Without `--all`, `check` prints no such line. A reference to a document that exists, with an absent section, is not a locked link.

The JSON output lists each diagnostic. It also lists each document with its number of recognized requirements.

The field `locked_links` is always in the output, with or without `--all`. It is a list of the locked links, in the order of path and line. Each entry has `path`, `line`, `target`, `pointer` and `commit`. `pointer` is the text after "points to" in the info line. `commit` is the full id of the commit that the pointer names, or `null`. The list is empty if there is no locked link.

The field `approvals` is always in the output too, after `locked_links`. It lists the approval commits that cleared a gate of SD910, in the order of the walk. Each entry has `commit` (the full id), `path` (the artifact that the commit approved) and `author` (the author e-mail). The list is empty with `[change] approval = "base"`, and also when no gate needed an approval commit ([diagnostics.md](diagnostics.md#checks-of-the-change-lifecycle)).

The profile sets the severity of each code ([profiles.md](profiles.md)). [diagnostics.md](diagnostics.md) gives each code.

In the JSON output, the `path` of SD705 to SD707 is a folder, not a file, for an area that has no summary.

With `--reports`, where `check` read the reports, the JSON output also has the top-level field `binds`, after `approvals`. It lists one object for each full tag that names a requirement, in the order of the tags. The field `requirement` (`<doc-id>#<key>`) comes first, then the fields of [the bind](#show).

`check` reads no report without `--reports`, with no `[evidence] reports` key, or when each code of the reports is off. The field is then not in the output. The text output has no line for each tag. The messages of SD616, SD617 and SD621 name the test and the case of each tag that needs work.

The reports do not check a requirement of a document with the status `draft`. With `--reports`, `check` counts the requirements of draft documents that a full `covers:` tag names. A requirement with 2 or more full tags counts once. A partial tag does not count. If the count is above 0, `check` prints this note on stderr, after the summary line:

```text
note: 2 covered requirement(s) are in draft documents; the reports do not check them
```

`--json` then has the number field `draft_covered`, after `binds`.

Since 0.10.4, SD625 also gives one warning for each draft document that holds a requirement with a full tag ([SD625](diagnostics.md#a-tag-in-a-draft-document-sd625)). It needs no report and no `--reports`.

With an absent or empty `[evidence] reports`, `check --reports` reads no report. It still gives the note and the field when a code of the group `proof` or `reports` is on. The output then has no `binds`, so `draft_covered` follows `approvals`.

With a key that is not empty, the note needs a read of the reports. The note and the field are absent with no `--reports`, with a count of 0 and in `lite`. The note changes no exit code. `status` shows the same count, also with no key ([status](#status)).

SD105 skips a tag that names a requirement of an `ADD` line of an `accepted` change. Where SD105 is on, `check` prints one note on stderr for each such change, in each profile. The note comes after the summary line, in the order of the slugs:

```text
note: 2 `covers:` tag(s) name requirements that the change `dose` adds; `spec-dna finish dose` creates them
```

The number counts the skipped tags of the change, full and partial. A note changes no exit code.

`--json` then has the field `notes`, before `documents`. It is an array with one object for each note: `{"code":"SD105","slug":"dose","count":2,"text":"..."}`. `text` is the note with no prefix `note:`. With no such note, the field is absent. The field `notes` of `check --json` holds objects, and the field `notes` of `status --json` holds strings.

## evidence

```text
spec-dna evidence run [--json] -- <program> [<arg>...]
spec-dna evidence stamp [--json]
```

The 2 subcommands bind the test reports to the code tree ([Test reports](test-report.md)). Each writes `<report>.stamp` next to a report that `[evidence] reports` matches. The stamp has a kind: `run` or `plain`.

### evidence run

`evidence run` runs the tests and writes the stamps in one process. The program starts with no shell, in the current folder, with the environment and the standard streams of spec-dna. Each argument after the first `--` goes to the program as it is, also `--json`. Put the options of `evidence run` before the `--`.

```sh
spec-dna evidence run -- pytest -q --junitxml=reports/junit.xml
```

1. Before it starts the program, the command computes the hash of the code tree. It also records the bytes and the modification time of each report that `[evidence] reports` matches.
2. After the program ends, it computes the hash again. If the 2 hashes differ, nothing gets a stamp, because no tree is valid for the whole run.
3. A report of the run is a file that `[evidence] reports` matches and that is new, or whose bytes or modification time changed. The command stamps each report of the run with the kind `run`. A file that the run did not write keeps its stamp. If the run wrote no report, nothing gets a stamp.

A stamp of the kind `run` holds the exit code and the command ([Test reports](test-report.md#the-code-tree-and-the-stamp)). It proves 3 facts:

- spec-dna started the program on one code tree;
- the tree was the same at the end;
- a process wrote the report during the run.

It does not prove that the program ran the tests, and a stamp has no signature ([What the reports do not prove](test-report.md#what-the-reports-do-not-prove)). Do not put a secret in an argument of the program, because a job can upload the stamp. Give a secret in the environment.

The output is ``ran `<program>` (exit <n>) at tree <hash>; stamped <n> report(s): <p> pass, <f> fail, <s> skip``, then one line `report <path>: <scope>` for each stamped report (see [The scope of a report](#the-scope-of-a-report)), then one line `kept <path>: the run did not write it` for each such file.

With `--json`, the output has `stamped`, `tree`, `exit`, `pass`, `fail`, `skip`, `reports` and `kept`. `reports` gives, for each report, its `path`, `format` (`junit` or `lines`), counts and `scope`. `kept` is the list of the files that the run did not write. The program shares the standard output, and its last line can have no end. Thus spec-dna prints an empty line before the JSON. The JSON is the last line.

A program that exits with another code than 0 still gives a stamp for each report of the run, with its exit code. The reason is that a failed case is a result of the run. The command then exits with 1.

With a key that is not empty, the command has these exit codes:

- 0: the program exited with 0, and each report of the run has its stamp.
- 1: one of these:
  - the program exited with another code (each report of the run has its stamp);
  - a refusal (nothing got a stamp), for one of these reasons:
    - git tracks a report;
    - the code tree changed during the run;
    - a signal ended the program;
    - the run wrote no report;
    - a report is unreadable.
- 2: usage (no `--`, or no program after it).
- 3: configuration (a glob of `[evidence] reports` that is absolute or has `..`, or a different pin).
- 4: the program cannot start, or a git or file error.

With an absent or empty `[evidence] reports`, `evidence run` stamps nothing. Thus a wrapper of the tests, such as a CI step or a `make` target, keeps its result before the key is set:

- The program starts with no shell and with the standard streams of spec-dna.
- The command reads no report, computes no tree hash and writes no stamp.
- After the program ends, the command prints this warning on stderr:

  ```text
  spec-dna: warning: `evidence run` stamped nothing: `[evidence] reports` in spec-dna.toml is absent or empty; set it to the globs of the report files (docs/guides/change.md#turn-the-reports-on-in-2-pull-requests)
  ```

- The exit code is the exit code of the program. A code outside 0 to 255 gives 1, and a signal that ends the program gives 1. A program that cannot start gives 4, with no warning.
- Without `--json`, the command writes nothing on stdout. With `--json`, the last line of stdout is `{"stamped":0,"tree":null,"exit":<n>,"pass":0,"fail":0,"skip":0,"reports":[],"kept":[]}`, where `<n>` is the exit code of the program. A signal gives no exit code, so it gives no object.

### evidence stamp

`evidence stamp` reads each file that `[evidence] reports` matches, and it writes `<report>.stamp` next to it:

```text
spec-dna-stamp 2
tree 3f2a9c1b7e0d4a11
report 9c1b7e0d4a113f2a
kind plain
```

`tree` is the hash of the code tree now, for a report with no scope. For a report with a scope it is the hash of the scope paths, and the stamp has the line `scope` ([The scope of a report](#the-scope-of-a-report)). `report` is the hash of the bytes of the report. Run the command after the tests, in the same job, so the stamp is exact. A plain stamp proves that someone stamped the report on this tree. It does not prove that the tests ran on this tree.

Before the write, the command looks for evidence that the report is older than the code tree. R1: an earlier stamp of the report names another tree and holds the same bytes, and nothing wrote the report after that stamp. R2: a file of the code tree has a modification time later than that of the report. For a report with a scope, the tree is the scope paths: R1 needs an old stamp with the same scope, and R2 looks at the files of the scope only. With evidence, the stamp gets the line `reused stamp <tree>` or `reused file <path>`. The command still writes the stamp and exits with 0. It prints a warning on stderr, and `check --reports` gives SD622 for the report ([Diagnostics](diagnostics.md#test-reports-sd613-to-sd617-and-sd621-to-sd624)).

It prints `stamped <n> report(s) at tree <hash>: <p> pass, <f> fail, <s> skip`, then one line `report <path>: <scope>` for each report ([The scope of a report](#the-scope-of-a-report)). With `--json`, the output has `stamped`, `tree`, `pass`, `fail`, `skip` and `reports`. `reports` gives, for each report, its `path`, `format` (`junit` or `lines`), counts, `scope` and `reused` (the evidence as a string, or `null`). `tree` is the hash of the whole code tree, also when a report has a scope.

It reads the whole set before it writes. If one report is unreadable, nothing gets a stamp. An empty report (0 bytes, or white space only) is unreadable: the message names the file and says `empty`. A report that git tracks is a refusal too, because a committed report can be a hand-written one.

The exit codes are:

- 0: stamped.
- 1: a report is unreadable, git tracks a report, or no file matches (nothing got a stamp).
- 2: usage (no `stamp` or `run`).
- 3: configuration (no `[evidence] reports`, a glob of it that is absolute or has `..`, or a different pin).
- 4: git or file error (also a folder of reports that exists and cannot be read).

### The scope of a report

A report that a table `[[evidence.scope]]` matches has a scope ([The table `[[evidence.scope]]`](config.md#the-table-evidencescope)). Its stamp holds the hash of the scope paths and the line `scope`, not the hash of the whole code tree. `evidence stamp` and `evidence run` print one line for each stamped report:

```text
report out/engine.xml: scope 14 paths matched by [[evidence.scope]] #1
report out/ui.xml: scope 1 path matched by [[evidence.scope]] #2, #3
report out/misc.xml: whole tree
```

- `scope <n> path(s) matched by [[evidence.scope]] #<i>`: `<n>` is the number of paths of the code tree that the scope matches. `#<i>` is the position of each table that matches the report, from 1, in the order of the file.
- `whole tree`: no table matches the report, so its stamp is the stamp of 0.10.4.

With `--json`, each object of `reports` has the field `scope`: `null` for the whole tree, else `{"tables":[<i>,...],"paths":<n>}`. The field `tree` of the summary stays the hash of the whole code tree.

Two warnings go to stderr. They do not stop the command, and the stamp is written:

- ``the glob `<glob>` of the scope of <report> (<tables>) matches no path of the code tree``: one warning for each scope glob that matches no path, also when another glob of the same scope matches. The glob adds nothing to the stamp until a path begins to match, so an edit of a path that a mistyped glob should have named leaves the report fresh. A glob that starts with `./` never matches, because the matcher reads `.` as a folder name. Braces are plain characters, so `src/{a,b}/**` does not mean "a or b": it matches a folder with that exact name. Write `src/a/**` and `src/b/**` as 2 globs. A scope of which no glob matches gives the line `scope 0 paths`, and one warning for each glob.
- ``<report> has a case of `<file>` of the code tree that the scope (<tables>) does not match``: an edit of that file keeps the stamp fresh. The command reads the attribute `file` of the cases of the report, with a leading `./` cut.

`evidence stamp` exits with 0 after these warnings. `evidence run` gives the exit code that it gives without them: 0 when the program exits with 0, and 1 when the program exits with another code (each report of the run still gets its stamp).

## system build

```text
spec-dna system build [--json]
spec-dna system build --check [--base <rev>] [--json]
```

`system build` makes the JSON export of the LikeC4 model of the project, and writes its stamp ([ADR 0063](adr/0063-the-system-model-is-a-likec4-export.md), [The table `system`](config.md#the-table-system)). `check` never starts LikeC4. With the table `[system]`, `check` reads the export and the stamp, and gives SD651 to SD655 ([The system model](diagnostics.md#the-system-model-sd651-to-sd655)). CI must run `spec-dna system build` before `check`. With `[system] tracked = true`, CI can run `spec-dna system build --check` instead.

The command does these steps, and stops at the first that fails:

1. It stops with exit code 3 if `[system] likec4` is absent.
2. It stops with exit code 3 if git tracks the export or the stamp, unless `[system] tracked` is `true`. It stops with exit code 1 if the export path, the stamp path or `[system] model` is a symbolic link, or goes through one.
3. It hashes the sources.
4. It runs `likec4 validate <model>`. An exit code other than 0 stops the command with exit code 1. The export alone does not show a broken model.
5. It runs `likec4 export json --skip-layout -o <temporary file> <model>`. The temporary file is in the folder of the export, and its name ends with `.json`, because LikeC4 adds that suffix to another name. The command removes it at the end.
6. It reads the temporary file. If it is not JSON, or it has no object `elements`, the command stops with exit code 1.
7. It gives each relation a stable id ([The relation ids](#the-relation-ids)).
8. It writes the export, and then the stamp. The stamp holds the hash of the bytes that the command writes. If the write of the stamp fails, the command puts the old export back (or removes the new export, if there was none) and exits with code 4.

A step that fails leaves the old export and the old stamp as they were, also a failed write of the stamp. The output of LikeC4 never goes to the standard output of spec-dna. If LikeC4 fails, spec-dna prints it to the standard error.

The program that runs LikeC4 is the first of these that exists. `system build --check` uses the same order.

1. The program that the environment variable `SPEC_DNA_LIKEC4` names.
2. The program that `[system] command` names ([config.md](config.md#the-table-system)).
3. `npx --yes likec4@<version>`. It needs Node 22.24.0 or later. It needs the network, unless LikeC4 is installed.

The program takes the same arguments as `likec4`. The value of the variable or of `command` is 1 program, not a command line: spec-dna does not split it, and it starts no shell. A value of `command` with a `/` is a path from the root of the repository, or an absolute path. A value with no `/` is a name for the search path. The program starts in the root of the repository, with no standard input. The key `likec4` stays required, and the stamp holds its value, whichever program runs.

The command starts the program 2 times, because `likec4 export json` has no option that fails on a model with errors: with LikeC4 1.62.0 it exits with 0 on such a model, and `likec4 validate` exits with 1. `--check` starts the program 2 times in the same way.

A program that cannot start gives exit code 4. The message names the source: the variable `SPEC_DNA_LIKEC4` or the key `[system] command`.

If `npx` is the program and the run fails, and the output of `npx` has the text `EBADDEVENGINES`, spec-dna adds 1 note to the standard error after that output. The text comes when the project pins another Node version in `devEngines`. The note says that `npx` refused to run LikeC4 for this reason, and it names the key `[system] command`. The exit code stays 1. With a program of the variable or of `command`, spec-dna adds no note. The guide shows how to run LikeC4 in a container ([LikeC4 in a container](guides/system-model.md#likec4-in-a-container)).

The stamp is the file `<export>.stamp`:

```text
spec-dna-system-stamp 1
sources 3f2a9c1b7e0d4a11
likec4 1.62.0
export 9c1b7e0d4a113f2a
```

- `sources` is the hash of the sources: the files below `[system] model` with the extension `.c4` or `.likec4`, and each file named `likec4.config.json`, that git tracks or does not ignore. The text that it hashes is the line `spec-dna-system 1`, then one line `<path> <hash of the bytes>` for each source, sorted by path.
- `likec4` is the version of the table, also when `SPEC_DNA_LIKEC4` or `[system] command` runs another one.
- `export` is the hash of the bytes of the export.

The output is one line: the export, the number of elements, the stamp and the 3 values of the stamp. With `--json`, the output has `export` and `stamp` (the paths), `likec4`, `sources`, `export_hash` and `elements`. `elements` is the number of keys of the object `elements` of the export. The command stops with exit code 3 before it runs LikeC4 if git tracks the export or the stamp. It warns on the standard error if git does not ignore them. It never edits `.gitignore`.

With `[system] tracked = true` ([config.md](config.md#the-table-system)), the command replaces an export and a stamp that git tracks. It does not warn that git does not ignore them. It warns on the standard error if git ignores one of them, because a clone then has no such file. The exit code stays 0.

The exit codes are:

- 0: built.
- 1: a run of LikeC4 failed, the export is not valid, or a path is a link (nothing changed).
- 2: usage (no `build`, or an unknown option).
- 3: configuration (no `[system] likec4`, a bad value, an export that git tracks (with `tracked` absent or `false`) or that is inside `.git`, or a different pin).
- 4: a file or git error, or a command that cannot start.

### The relation ids

With LikeC4 1.62.0, the same sources in another folder give other relation ids. The folder can be deeper, it can have a space or another name, or it can be a git worktree. The export differs in these ids only, except in the cases below. Step 7 replaces them, so a build of the same sources in any folder gives the same export and the same stamp. 3 cases are left, and 0.12.1 has them too. LikeC4 writes an absolute path into the export for a local icon and for a link that leaves the folder of the model, so the bytes of such an export, and the id of a relation that has such a link, depend on the folder. LikeC4 gives a view that has no name (`view of x {`) an id such as `view_bg97od` that depends on the folder. If an id of LikeC4 has only digits, JavaScript puts that key first in the object, so the order of the relations, and the new ids of 2 relations with the same text, can depend on the folder. In a run of 30 relations, 2 orders came out in 60 folders.

The new id is the letter `r` and the first 16 hexadecimal digits of the SHA-256 of the text of the relation without its field `id`. The text has no space between its tokens (a space inside a title or a description stays), and its keys keep the order of the export. If 2 or more relations have the same text, the hash also takes a line break and the number of the relation among them, counted from 0 in the order of the export. The command treats the relations of the model and the relations of the deployment in the same way.

The command replaces an id in these places and nowhere else: the key and the field `id` of each relation in the objects `relations` and `deployments.relations`, and each entry of the lists `relations` of the edges of the views. All other bytes stay as LikeC4 wrote them.

If the id of a relation is also in another place of the export, the command cannot know what that place means. It then writes the export of LikeC4 as it is, prints 1 warning on the standard error that starts with `spec-dna: warning:` and names the id, and exits with 0. It does the same if the field `id` of a relation differs from its key, or if a relation is not an object. The line of `upgrade` stays after such a build.

The ids are stable for 1 version of LikeC4. An export of 0.12.1 has other ids. `check` and `system build --check` do not read the ids, so that export stays fresh until the next `system build`. `spec-dna upgrade` says this in 1 line ([Upgrade spec-dna](guides/upgrade.md#the-steps)).

### system build --check

`system build --check` proves that the elements and the relations (source, target and title) of the export on the disk are those that LikeC4 gives now. It changes no file of the tree. It does these steps, and stops at the first that fails:

1. It stops with exit code 3 if `[system] likec4` is absent.
2. It reads the export and the stamp as `check` does. If SD651 or SD652 would report them, it stops with exit code 1 and prints the cause of that diagnostic. It does this also when the profile turns these codes off.
3. It checks that the folder of the export takes a file. If not, it stops with exit code 4. Then it runs `likec4 validate <model>` and `likec4 export json --skip-layout -o <temporary file> <model>`, with the runner, the exit codes and the messages of `system build`. The temporary file is in the folder of the export. The command removes it at each end, except when a signal (SIGINT or SIGTERM) ends it.
4. It compares the 2 exports.

The comparison reads the parts that spec-dna reads:

- The elements, with all their fields. The order of the keys of an object does not count.
- The relations, as the sorted triples of source, target and title.

It does not compare the ids of the relations, the views, the project or any other part. An export of 0.12.1 has other relation ids than the export of the same sources now ([The relation ids](#the-relation-ids)). The first difference is, in this order: an element that only 1 export has (the first id in sorted order); an element with a field that differs (the first id, and the first field in sorted order); a count of relations that differs; the first relation triple that differs. The message names the element and the field, and it does not show a value. A title of a relation is cut to 80 characters.

If there is no difference, the command prints 1 line on the standard output and exits with 0:

```text
.spec-dna/system.json is true: LikeC4 1.62.0 gives the same 2 elements and 1 relations
```

If there is a difference, the command prints 1 line on the standard error and exits with 1:

```text
spec-dna: system build --check: the element `shop.db` has another value of the field `title` in the export on disk and in the run of LikeC4; run `spec-dna system build`
```

With `--json`, the command prints 1 object on the standard output, and a difference also prints its line on the standard error. The keys are `ok`, `export`, `likec4`, `elements`, `relations` and `difference`. `elements` and `relations` are the counts of the export on the disk. They are `null` if step 2 stops the command. `difference` is a string, or `null` if `ok` is `true`. A stop of step 1 or step 3 (exit code 3, 4, or 1 for a failed run of LikeC4) prints no object. The exit codes are the codes of the command without `--json`.

`--check` takes no other option than `--json` and `--base` (and `--no-cache`, which each command takes). Another option gives exit code 2, and so does `--check` on another command. `--check` starts the same program as `system build`, and so it needs Node when the program is `npx`. It needs no `tracked = true`: it reads the export that the table names. `check` says if the export is fresh. `--check` says if the export is true. A CI job for a committed export runs both ([CI with a committed export](guides/system-model.md#ci-with-a-committed-export)).

### system build --check --base

`system build --check --base <rev>` skips the run of LikeC4 when 5 items of the working tree are equal to those of the commit `<rev>` ([ADR 0065](adr/0065-a-stable-export-and-a-cheap-check.md)). The command compares files. It does not read the model, and it cannot see a change of a file outside the model folder that LikeC4 reads in another way than the rules below name. `<rev>` is a name that spec-dna resolves to a commit as `<rev>^{commit}`, such as `origin/main` or a commit id. A form that this does not resolve, such as `:/text`, is refused: the command runs the whole check. `--base` needs `--check`: `system build --base <rev>` with no `--check` gives exit code 2, and it starts no program.

The command first does steps 1 and 2 of `--check`. It stops with exit code 3 if `[system] likec4` is absent. It stops with exit code 1 and the cause if the export is stale or unreadable, and it does not skip. It refuses a link in the path of the export, the stamp or the model. Then it compares 5 items of the working tree with their state in the commit. It compares content, not `git diff`, so a file that git ignores counts:

1. The files of the model: each file below the folder `[system] model`, as a path and bytes. The commit has its tracked files. The working tree has each file on the disk, also a file that git ignores, because LikeC4 reads it. Any file counts, not only the sources that the stamp hashes: LikeC4 also reads, for example, `.likec4rc` and a file of another extension. The command follows no link. The item also differs if a symbolic link or a submodule is below the folder, in the commit or on the disk, because LikeC4 can then read a file outside the folder, and the command cannot see that file. It also differs if the folder has a configuration file of LikeC4 that is not safe, in the commit or on the disk. A configuration file is a file whose name starts with `likec4.config` or with `.likec4` (upper and lower case are the same). It is safe only if all of these are true: its name ends with `.json` or is `.likec4rc` (so a script such as `likec4.config.mjs`, and a `.jsonc` file, are not safe); its text is valid JSON (so a file with a comment, or with JSON5, is not safe); and its top level is an object whose keys are all in this list: `$schema`, `name`, `title`, `contactPerson`, `exclude` and `implicitViews`. A key that JSON writes with an escape counts as the name that it decodes to. Any other key, such as `include` or `extends`, makes the file not safe, because it can make LikeC4 read a file outside the folder, and a key that is not known may do the same. A script can import a module outside the folder. If LikeC4 cannot load an extended file, it drops the whole configuration, and a key such as `exclude` no longer applies. The command cannot see these files. The item also differs if a path below the folder has a backslash, because LikeC4 takes the name of a file after the last `/` or `\`, so the command cannot tell if the name is a configuration file.
2. The bytes of the export. The item also differs if the export has the text `file://`: LikeC4 writes the absolute path of the folder there (for a local icon or a link), and the whole check can fail in another folder.
3. The bytes of the stamp.
4. The table `[system]`: all its keys, read from `spec-dna.toml` of the commit and of the working tree.
5. The bytes of the script that `[system] command` names, and its executable bit (the owner bit, as git records it), if the value has a `/`. A value with no `/` is a name on the search path, and it has no item.

A file that is absent in the commit or in the working tree differs. A path of the script that a commit cannot hold (an absolute path, or a path with `..`) always differs, so it never skips. An export that git ignores, with `tracked = false`, is absent in the commit, so it never skips.

If the 5 items are equal, the command does not start LikeC4, writes no file and exits with 0. It prints 1 line on the standard output:

```text
.spec-dna/system.json: skipped LikeC4 1.62.0: the files of the model, the export, the stamp, the table [system] and the script of `[system] command` (if it names one) are equal to those of `origin/main`; this is safe only if `origin/main` passed `system build --check`
```

If 1 item differs, or spec-dna cannot resolve `<rev>` to a commit, the command runs the whole check, as without `--base`. It first prints 1 line on the standard error that names the first item that differs, in the order above:

```text
spec-dna: note: system build --check: the export differs from `origin/main`; it runs LikeC4
```

The result, the output and the exit codes are then those of the whole check. A hand edit of the export without a new stamp fails at the first step with exit code 1, and LikeC4 does not start. A hand edit with a new stamp that matches the edited export differs from the export of the commit, so the whole check runs and fails with exit code 1. An edit of a source makes the export stale, so the command stops with exit code 1 at the first step, as without `--base`. An edit of another file below the model folder, of `[system]` or of the script runs the whole check: it exits with 0 if the export is true, and with 1 if not. A model folder that has a configuration file that is not safe always runs LikeC4. An edit of a file outside the model folder, and outside the other 4 items, does not run LikeC4, if the folder has no link, no submodule and no configuration that is not safe. The command cannot see a file that LikeC4 reads in another way.

With `--json`, the object has the 6 keys of `--check` and 2 more: `skipped` (`true` if the command skipped LikeC4) and `base` (`<rev>` as given). With `--base`, each object has these 2 keys, also the object of a stop by step 2. Without `--base`, the output has no such keys.

What the skip assumes: the commit `<rev>` itself passed `system build --check`. The command does not prove this. What it does not compare: the program that the script starts, the version of Node, the variable `SPEC_DNA_LIKEC4`, the variable `NODE_OPTIONS`, and a `devEngines` key of a `package.json` above the model folder. A change of one of these does not run LikeC4. Use `--base` for the check of a pull request against its target branch, and run the whole check on the target branch.

These limits keep the skip safe, and they can stop it when nothing changed:

- With `core.autocrlf=true`, the files on the disk differ from the files of the commit, so an unchanged checkout never skips.
- A script, or a source, that is a link in the commit never skips.
- An export that has the text `file://` never skips.
- A file below the model folder that git ignores, or junk there such as `.DS_Store`, stops the skip.
- A configuration script in the model folder, such as `likec4.config.mjs`, stops the skip.

One run on one machine, with LikeC4 1.62.0 and the release build, on the repository of spec-dna (a model folder of 1 file): 5 runs of a skip took 40 to 49 ms, and 5 runs of the whole check took 939 to 965 ms. The skip walks the model folder and runs a few git commands, so its time grows with the files below the folder. The time of the whole check depends on the model and on LikeC4.

## context

```text
spec-dna context <target>... [--path <file>]... [--budget <chars>] [--query <text>] [--group <name>] [--include-inactive]
spec-dna context --query <text> [--budget <chars>] [--group <name>] [--include-inactive]
```

With no target and no `--path`, `context` needs `--query`, and it is a [search](#search-with-no-target). With a target or a `--path`, `context` prints the sections that an agent needs, in this order:

1. The sections that `[conventions]` names for the type of each target ([show](#show)).
2. The summaries of the areas that the request reaches, and the top documents above them (the tier `summary`, below).
3. The first tier: each rule whose `applies-to` matches an entry or a path, and each rule with no `applies-to` (it applies to the whole project). Also each top file (`product`, `system` or `terms`) whose `applies-to` matches. A top file with no `applies-to` is not in a task context, but a target can name it.
4. The entry documents or sections.
5. For a code path: the sections that cite the file by its path, or by an identifier that is in the file ([diagnostics.md](diagnostics.md#code-citations)). A code path is a target or a `--path`, and it can be an untracked file or a file that does not exist yet. The documents do not need `applies-to`. These rules tell a code path from an error:
    - A positional target can be no document, no section and no file. Such a target is a code path when it has a `/` or a file extension and has no `#`. Then `context` reads it as it reads `--path` with the same text.
    - A `.` segment and an empty segment do not count, so `.//src/new.rs` is `src/new.rs`.
    - A word with no `/` and no extension, such as `notes`, is an error.
    - An absolute path, and a path with a `..` segment, are errors too, because they leave the repository, as in 0.8.1.
    - An extension has a letter, so the `.2` of `v1.2` is no extension.
    - A target with no extension can have a first folder that is the first folder of a document id. Such a target is a mistyped id, and it is an error too (exit code 5). Examples are a misspelled `adr/0028-roll-up-and-summaires`, `ADR/0028` or `adr/0028`. The case of a letter does not count in the folder.
    - A target with an extension is a path, because a document id has none. For example, `adr/0028-roll-up.md` is a path that does not exist, and its context is empty.
    - A target such as `src/brand/new`, with a folder that no id starts with, is a code path.
6. The requirement sections and the summary of the best documents that cite the file.
7. The other normative documents whose `applies-to` matches an entry or a path, and the sections that cite only a directory of the path.
8. The `depends-on` targets at depth 1, and the linked accepted decisions as summaries.
9. The other sections.
10. The spec, the plan and the intent of each started change that names the path (the tier `change`, [below](#the-started-change-of-a-source-file)). This item applies only to a request with a code path, no document target and no `--query`. The tier packs first, and it comes last in the output.

The rules and top files of item 3 have a share of the budget. They are in full only inside the share. Above it, each one is a short entry, or in full while the share has room. With `--query`, a rule or top file whose sections match the query comes first. No document of item 3 drops out of the output. [The share of the rules and top files](#the-share-of-the-rules-and-top-files) gives the rules.

The tier `summary` ([design](dev/0.8.0.md#d56-context-the-tier-summary)) exists only in a project that has a roll-up document: a `summary`, or a `system` or `product` document with `rests-on` ([refresh](#refresh)). It serves the chain of the request:

- Each `product` document with `rests-on`, then each `system` document with `rests-on`.
- The summary of the area of each document of a source layer that the plan serves, and the summaries of the areas above it. The source layers are the layer `requirements`, or the layers that `rolls-up` names ([config.md](config.md#the-key-rolls-up)). An active `requirements`, `interface` or `rule` document counts, and so does an `accepted` decision, and a research document that a target names. A document that the plan only links does not count. A document outside the folder of an area is in the root area: it reaches only the `product` and `system` documents. The key `areas` and the option `--group` keep their rule of the first folder of the layer `requirements`.
- The order is top down: `product`, `system`, then the summaries from the shallow folder to the deep one. For each document, the title section comes first, then the other sections in heading order.

The tier fills its sections in this order:

- first, the title section of each document, from the deepest summary up to `product`;
- then, the other sections in the same order of the documents.

The first sections of this order are in full, the next ones are stubs, and the last ones are not listed. The output keeps the order from the top down.

The tier, in full text and in stubs together, uses at most a half of the budget: 4,000 of the 8,000 characters of the default. A half is a cap, not a promise. The room that the tier leaves depends on the request. The tier does not keep the room of the stub lines of the sections that get their room after it, such as the linked documents. All stub lines share a cap of a half of the budget, and the stub lines of the tier come before them. At a small budget, `context` can thus list fewer stub lines of linked documents than the same tree with no roll-up.

With a document target or with `--query`, the tier never takes the room that the entry and the citing sections need in full. This applies also with a code path. Thus the tier has less than a half when these sections are large. With `--query` and no document target, the citing sections often fill the budget, and the tier then gets little room or none.

With a document target, assume that a tree with no roll-up serves an entry section in full. Then the same tree with a roll-up serves it in full too. A summary of 3,000 characters (its soft budget) is in full at the default budget. This applies when no deeper summary comes first and the entry is small. A lone summary of 6,000 characters (its hard budget) is in full from a budget of about 12,200 characters. A deeper summary before it moves that point up.

A source file gets the summaries of its areas before most of its detail ([ADR 0035](adr/0035-summaries-for-a-source-file.md)). This applies with a code path, no document target and no `--query`. The output keeps its order. The sections get their room in the budget in this order:

1. The best detail section.
2. The tier.
3. All other sections, the first tier included. They keep the order of the list above.

The best detail section is the first section after the first tier that `context` can serve in full. A section that is too large for the room is never the best detail section. `context` takes the first of these that fits, in the order of the list above:

- A section that is in full when the first tier gets its room before it, and the tier `summary` gets none.
- If there is no such section, a section that fits when it gets its room before the first tier.

Usually the best detail section comes from the best document that cites the file. When the first tier leaves only a small room, it can be a small section, such as a title section. A larger section of a better document is then not the best one. With no such citation, it comes from a document whose `applies-to` matches the path, or from a citation of a directory. It is never one of "the other sections" (item 9) or a section of a linked document. If no section fits, there is no best detail section, and no section needs that room.

The share of the tier is at most a half of the budget, and it never takes the room of the best detail section. In these limits, the tier gets the room that the first tier and the best detail section leave. It always gets at least the floor, if the best detail section leaves that room. The floor has the room of the first title section of the tier in full, and of one stub line for each other title section. It is at most a quarter of the budget.

Thus a project with many rules still gets the summary of an area. The comparison is with the same tree with no roll-up. The goal is that its rules lose at most the room of the best detail section and of the floor. A stub line that a rule keeps is no part of this loss.

This is a goal, not a guarantee, because a section is in full or not. A rule is never absent from the output: if this order leaves a document of the first tier with no line, the first tier gets its room before item 1. The first tier also gets its room first when it is short entries ([The share of the rules and top files](#the-share-of-the-rules-and-top-files)).

A summary is not in full at each budget:

- If the first title section is larger than a quarter of the budget, the floor has the room of the stub lines only. With many rules, `context` can then list the title sections and serve none in full.
- Where the best detail section only just fits, the tier can have no room.

A document of the tier is in no other tier. A target that names the document makes it an entry, and `[conventions]` can name a section of it. If the layer of the summaries has `context = "on-request"`, `context` counts the summaries and does not serve them.

A document of the tier is stale when it has a finding of SD641 or SD642 ([diagnostics.md](diagnostics.md#roll-up-sd641-to-sd649)). The profile does not change this: a document is stale also where `check` turns those codes off. Its header has the word `stale` after the tier, for example `<!-- summaries/valves h:5d0e7c2a91b3f4e8 summary summary stale -->`. The header gives the type `summary`, then the tier `summary`. The stub line of a stale document ends with `[stale]`.

With `--json`, a stale unit has `"stale":true`, and the other units have no such field. The tier has the new value `summary` in the field `tier`. The word `stale` does not prove that a current summary is true. A tree with no roll-up document has no tier, and the output is the same as before.

The order of the layers sets the order of the first tier. It also orders the documents of one citation class (cite the file, cite an identifier, or cite a directory). The layers come by level, from 0 up. The layers of one level keep the order of the `[layers.*]` tables in `spec-dna.toml`, or the order of the default graph. In the default graph, `foundation` comes before `rules`. `spec-dna layer list` shows the level of each layer ([The table `layers`](config.md#the-table-layers)).

`context` does not serve the documents of a layer with `context = "on-request"`, unless a target names them. `show` always reads them. `context` counts the documents of these layers that the request reaches, in one line after the listed sections, and lists no file:

```text
<!-- on-request, not served: research 1, intent 1, incidents 2; name a document as target to serve it -->
```

The layers are in the order of `context`. The line is not in the output if the request reaches no such document. In the default graph, `research`, `intent`, `incidents` and `pending` are `on-request`. A layer with `context = "always"` can fill the plan without a named target. `context` serves no `research` document in any layer, unless a target names it. The `--json` output has no count.

`--group <name>` serves no document of an area outside the group. A group is a name of `[groups]` and its areas ([Areas and groups](dev/0.6.0.md#areas-and-groups)). A document has an area in 2 cases: it is a `requirements` document under `<folder of the layer>/<area>/`, or it is an `intent` with `areas`. A document with no area, such as a rule, a decision or a procedure, is in every group. A target that names a document of another area serves it. `context` counts the documents that it does not serve in one line after the listed sections:

```text
<!-- group operations: 2 documents of another area not served; name a document as target to serve it -->
```

The line says `1 document` for one document. It is not in the output if the count is 0. The `--json` output has no count. An unknown group, or a file with no `[groups]` table, is a usage error (exit code 2).

`context` serves at most 8 documents and 5 summaries that cite a file. It lists the other sections that cite the file.

In a layer with `context = "always"`, `context` lists an intent, an incident or a roadmap that cites the file. It does not serve that document.

In a document with requirements, the requirement sections come first, then the title section. `context` lists the other sections of that document.

`context` does not serve a superseded, retired or rejected document. It lists the document with its status and its successor. A target that names the document, or `--include-inactive`, makes `context` serve it.

If a section does not fit the budget, `context` lists its id, hash and size. Each section has its id and hash.

With `--query` (the task in plain words) and a target, the sections that match its words come first. BM25 ranks them, without a network or a model. Use this option for long documents without requirement lists.

The rank gives a section that matches more weight for each word of the query that the title of its document has. 2 words match if they are equal. They also match if the first one starts the second one, has 4 characters or more, and the second one has at most 3 more characters. If 1 of the 2 words has a letter outside ASCII, they also match if their common start has 4 characters or more, and each word has at most 3 more characters than it.

`--query` uses at most 40 terms. `context` drops the function words and the repeats first, and then keeps the first 40 terms in the order of the query. With more terms, the text output has the line `<!-- N more terms of the query were not used (limit 40) -->` (for 1 term: `<!-- 1 more term of the query was not used (limit 40) -->`), and `--json` has the key `ignored_terms`, a number, after `query`. A query of 40 terms or fewer has neither. A term longer than 64 characters is cut to 64 characters for the match. The first line of the text output shows each term cut to 40 characters, with `...` after a cut term. In a search, the budget counts the line. With a target, the budget does not count it, as for the other comment lines.

A `--query` can have no term: it has no word of 2 characters or more that is not a function word (for example, it is empty or it has only spaces). No word ranks a document then, and the exit code is 0. In a search, the text output has the line `<!-- the query has no terms, so nothing was ranked -->`, and `--json` has the key `note` with the same text, after `query`. A search also keeps its line `no document matches the query`. A request with a target or a `--path` has no such line and no such key. A query with 1 term or more has neither the line nor the key. A search with an [exact piece](#the-exact-pieces-of-a-query) that names a document of the search has neither the 2 lines nor the key.

### The exact pieces of a query

The text of `--query` also has pieces: the text between white space, with `"`, `'`, a backtick, `,`, `;`, `:`, `.`, `(`, `)`, `[`, `]`, `<`, `>`, `?` and `!` cut at both ends. A piece is exact when it is the id of a document, or the key of a requirement of a document. The case of a letter counts. An id gives its document. A key gives the section of its requirement. The first 100 pieces count (a piece that is empty after the cut counts too), in the order of the pieces and then of the documents. Only a search uses the pieces. The words of the query rank the other documents as before.

- In a [search](#search-with-no-target), a document that an exact piece names is the first of the list of its type, also when none of its words match. The exact documents of one list are in the order of the words: the best one first, and the id breaks a tie. The list keeps each document that it has in 0.10.0, and an exact document that it has not is added, at most 5 for each list. So a list can be longer than its limit. The limit of the list `documents` and its rule of 90% count the documents of 0.10.0 only, and so does the count that decides which documents of the first list match. When the budget is tight, the line of an added document takes room, and the last lines or a section of a rule can lose room. Its item is the section of its first key, or for an id only the best section that matches the words. A document that the first list has stays in the first list, and it comes first there. The item of a key names the section of the key, as `id#anchor`, and `--json` has its `anchor`. When the first list is in short, that section follows the sections that match in 0.10.0 (at most 5 such sections are added). It has a place only when each line, each line of headings and each section of 0.10.0 keeps its room. A document of another area (`--group`) is not added.
- A request with a target or a `--path` does not use the exact pieces. The words rank its sections as in 0.10.0, so a key such as `no-public-release` is still split into words there.
- A search that has an exact piece that names a document of the search has no note "the query has no terms" and no note "no document matches the query". A document of another area does not count. The first line shows the words only.

A query with no exact piece gives the output of 0.10.0.

### The share of the rules and top files

This rule applies to each request with a target or a `--path` ([ADR 0045](adr/0045-the-adopt-flow-and-the-binding-rules.md), amendment of 2026-12-16). A [search](#search-with-no-target) reads the share for its first list only.

The first tier is item 3 of the list above: the rules and top files of the request. These documents keep their own rules and are not in the first tier: a document that a target names (an entry), and a document of the tier `summary`. A section that `[conventions]` names keeps its place.

The share is `1/RULE_SHARE` of the budget that the tier `change` leaves. It is a half: 4,000 of the 8,000 characters of the default, with no tier `change`. It is a constant of the build. No key and no option change it.

The full text of the first tier is the characters of its sections as `context` plans them. A section in full counts its header line and its text. A section that the plan only lists counts its stub line. With `--query`, a section that matches can be in full, so the query can change the full text.

The first tier has one of 2 forms:

- In full, when its full text fits in the share. `context` packs as before this rule, and the output does not change. If that packing leaves a document of the first tier with no line, the first tier packs again: in full, after the tier `change` and before all other sections. Only then does the output change.
- Short entries, when its full text is over the share. Each document is a short entry, or it is in full when the share has room for it ([below](#the-packing-of-the-short-entries)).

#### The short entry

A short entry has up to 5 parts, in this order:

1. The line of the document: ``- `<id>` <type>, <chars> chars: <title>``. `<chars>` is the size of the body, as in a search. A title of more than 80 characters is cut to 80, with `...` after it.
2. The read line, with 2 spaces before it. It says that the entry is not the text, and it gives the command that reads the text:

    ```text
      not the text: read it with `spec-dna show rules/example`
    ```

    Each short entry of a first tier over its share has this line. A first tier inside its share has no read line.

    An id with a character other than `A-Za-z0-9._/#:@+-` is in single quotes, so that a POSIX shell gives it to `show` as one argument. A `'` in the id is `'\''`. The code span has 1 backtick more than the longest run of backticks in the id. For the ids `a b` and ``a`b``:

    ```text
      not the text: read it with `spec-dna show 'a b'`
      not the text: read it with ``spec-dna show 'a`b'``
    ```

    `show` does not find an id with a `#`, a `:` with no `/` before it, a `-` at the start, or `@` and 4 to 64 hex digits at the end. Quotes do not change that. Read such a document with `spec-dna show ./<path>`.
3. The line of its headings: `sections: <heading>; <heading>; and <n> more`, with 2 spaces before it. The headings are those of the top level below the title: of the other sections of the document, those with the smallest level number (`##` comes before `###`). The line has at most 12 of them, in the order of the document, each cut to 40 characters with `...` after it. `and <n> more` counts the other headings of that level, and it is not there when there are none. A document with no such heading has no line of headings.
4. Its title section: the first section of level 1, in full, with its header line, as `context` serves a section. This is the summary of the document. A document with no section of level 1, or with no text below its title, has none.
5. Its sections that match the query ([below](#the-sections-that-match-the-query)), each with its header line, its text and an empty line, as the title section has. A request with no match has none.

In the output, the short entries come after the sections of `[conventions]` and before all other sections, in the order of the layers, below this line:

```text
<!-- rules and top files in short; read the rest with `spec-dna show <id>` -->
```

#### The sections that match the query

This rule applies to a request with a target or a `--path` and with `--query` ([ADR 0053](adr/0053-rules-that-match-a-query.md)). A rule or top file of the first tier matches when the query has 1 or more terms and 1 or more of its sections has a score above 0 in the rank of the request, as for any other document. A section that `[conventions]` names is not a match. With no `--query`, no document matches.

The documents that match come first in the first tier, the best first: by the score of their best section, then in the order of the layers. A document that matches is served in one of 2 ways:

- In full, when its full text, less its id line and its read line, fits in the room of the share.
- Else in its short entry. Each of its sections that match is in the entry in full while the share has room, by score and then in the order of the document. A section that does not fit is not there, and a later section can fit. A title section that this step takes is in `matched`, and `title_section` is null.

#### The packing of the short entries

The first tier packs after the tier `change` and before all other sections, the sections of `[conventions]` included, in 5 steps:

1. The line of each document and its read line. These lines are never cut. With many documents, they can be over the share and over the budget. `used` counts them, so `used` can be more than the budget.
2. The documents that match, as [the sections that match the query](#the-sections-that-match-the-query) give. A document whose full text, less its 2 lines, fits is in full. Another document has its sections that match in its short entry.
3. The line of headings of each document, in the order of the layers, while the share has room. A line that does not fit is not in the output, and a later line can still fit.
4. The title section of each document that has one, in the same order and by the same rule. A title section that step 2 took is not there twice.
5. The full text of each document that is still a short entry, in the same order and by the same rule. It costs its full text less the parts of its short entry.

`used` counts each part, a section with its header line. The comment line above the short entries does not count, as for the other comment lines. When the line of a document goes because a section of the document is in the output for another reason, its read line goes with it.

The short entries of the documents that match come first, in the order of step 2. The other short entries follow in the order of the layers.

A document that step 2 or step 5 takes in full serves its sections as a first tier in full does, in their place in the output, and it has no short entry. A short entry serves no section but the parts above: no other section in full and no stub line, except the sections that [the request selects](#the-sections-that-the-request-selects). The line of omitted sections does not count the sections of a short entry, but it counts a selected section that has no room. The counts `sections in full` and `listed` of the first line do not count the short entries or their sections that match.

The other sections pack as before, in the budget that the tier `change` and the first tier leave. For a code path with no document target and no `--query`, the first tier thus gets its room before the best detail section and the tier `summary`.

Thus each document of the first tier is in each output, at each budget, `--budget 0` included.

With `--json`, the key `short` holds the short entries, after `omitted`, `summary_by` and `changes`, and before `units`. Each item has these keys:

- `id`, `type`, `title` (not cut) and `chars`;
- `headings`: the headings of the line of headings, not cut, or an empty list with no such line;
- `more`: the number of the headings of the top level that `headings` does not hold;
- `title_section`: `id`, `hash`, `chars` and `text`, or `null` when the entry has no title section;
- `matched`, after `title_section`: the sections that match, in their order, each with `id`, `hash`, `chars` and `text`. An item with no such section has no key `matched`.

The items of `short` are in the order of the output. `--json` has no key for the read line. A document in full is in `units`, as before. A request with no short entry has no key `short`.

#### The sections that the request selects

This rule applies to a request with a target or a `--path` ([ADR 0055](adr/0055-sections-that-a-request-selects-in-a-short-entry.md)). A short entry has none of the other sections of its document. 0.10.0 left out each section that the request selects too. Now these sections are selected, and the output has them:

- A section of items 5 to 7 of the list above: a section that cites a path of the request by its path or by an identifier of the file, a requirement section, an outcome or an amendment of a citing document, and a section that cites only a directory of the path. The plan limits the citing documents and the summaries as it limits them for any other document. It makes no difference whether the section has requirements or is narrative.
- A section that a `depends-on` entry names with a section, such as `terms#housing`, in an entry document, or in a citing document that is normative and active, among the first 5 that the plan reads for dependencies. A `depends-on` entry that names a whole document selects no section.

A selected section of a short entry packs after all other sections, in the room that they leave. If it can be in full and is not, the output is packed a second time with a smaller share of the first tier: the section comes before the other text of the first tier (the sections that match the query, the headings, the title sections and the documents in full), which gets what is left of its share. The other sections do not change, each document of the first tier stays in the output as a short entry or in full, and no section that cites a path, matches the query or is selected by a `depends-on` entry of the first 5 citing documents loses its text; if the second packing cannot give that, the output is the output of 0.10.1 ([ADR 0055](adr/0055-sections-that-a-request-selects-in-a-short-entry.md), amendment of 2026-12-26). First each one gets a stub line, in the order of the steps above. Then each one that can be in full gets its full text, in the same order, while the room lasts. A section that does not fit is in the count `omitted`, and a section is never cut. So the other sections keep their rank and their room: each section of the other tiers that 0.10.0 serves in full is in full now. When the other sections fill the budget, a selected section has no room and is not in the output. 0.10.0 had no selected section at all.

The title section that the entry has, and a section that the entry has because it matches the query, stay in the entry, and `context` serves no section twice. In the second packing, a title section that neither cites a path nor matches the query can leave the entry. A title section that the share leaves out of the entry is a section like the others. The id line of the entry stays, unless a convention names a section of its document: then 0.10.0 drops it too. The key `short` has the entries that the output has. The first line counts the section in `sections in full` or `listed`, as for any other section, and `--json` has it in `units`.

A first tier in full, a request that selects no section, a search and `stats --order` do not change.

#### The characters of each request

`stats --order` and `adopt` give the characters that `used` counts for a first tier of the documents that are always served ([stats --order](#stats---order)), with the share of `context.budget`, no tier `change` and no `--query`. It is the full text when that fits in the share, else the characters of the 5 steps with no match. These include the read lines. The form is `in full` or `short entries`: `short entries` when 1 or more documents have a short entry. One function gives the number and the form to `context`, `stats --order` and `adopt`, and it runs no request.

A request with the same first tier, the same share and no match gives the same short entries, and at most the full text in the form `in full`. A request can differ in these cases:

- a target adds the rules and top files whose `applies-to` matches it, and a target that names one of these documents takes it out of the first tier;
- the tier `summary` takes a `product` or `system` document with `rests-on`;
- `--query` can change the full text and add sections that match, and `--budget` and the tier `change` change the share.

### Search with no target

`context --query` with no target and no `--path` finds the documents for a task or a question ([ADR 0046](adr/0046-search-with-no-target.md)). It prints no section text, but the text of the best section of each rule or top file that matches ([below](#the-rules-and-top-files-that-match-in-a-search)). Read another section with `spec-dna show <id>#<anchor>`. The output has these lists:

| List | Content | Limit |
| --- | --- | --- |
| `rules for each target` | Each rule with no `applies-to` or with the entry `**`, and each top file with the entry `**`, as [`stats --order`](#stats---order) counts them. Each item also has the headings of its sections. When the list is [in short](#the-first-list-in-short), each item also has the read line | None |
| `summaries` | The summaries that match | 3 |
| `documents` | The other active documents that match | 10, or up to 15 when the scores are close |
| `inactive documents` | The inactive documents of each type that match, with no `--include-inactive` | 3 |
| `research and on-request documents` | The `research` documents and the documents of the layers with `context = "on-request"` that match | 3 |

Each item has the id, the type, the size in characters and the title of its document. These rules apply:

- A document is in 1 list at most.
- The score of a document is the score of its best section. Documents with the same score come by id.
- The anchor of an item is that of the best section below the title. If only the title section matches, the item has no anchor. The item of an exact key has the anchor of the section of the key.
- `documents` lists its first 10 documents. After the 10th, it adds each next document with a score of 90% or more of the score of the 10th, up to 15 documents in all. No key or option changes these numbers. The exact documents that a list lacks come in addition ([the exact pieces](#the-exact-pieces-of-a-query)): at most 5 for each list.
- An inactive document has the status `superseded`, `retired`, `rejected` or `closed`. The search ranks it together with the active documents, so the scores do not change with `--include-inactive`.
- With no `--include-inactive`, an inactive document is only in `inactive documents`, also when it is a summary, a `research` document or a document of an `on-request` layer.
- With `--include-inactive`, an inactive document is in the list of its kind, by its score, and the list `inactive documents` is not in the output.
- The line of an inactive document ends with its status and its successors, as a stub line does: ``[<status>; successor: `<id>`]``, or `[<status>]` with no successor.
- A stub of `mv` and a generated index are in no list.
- `--group` keeps its meaning, and one line counts the documents of another area that match, the inactive ones too.
- The output stays inside `context.budget`, or `--budget`. The lines of the documents come first, then the sections of the part that match, and the headings take the room that is left ([The budget of a search](#the-budget-of-a-search)). One line says how many lines did not fit. The line does not count a section that does not fit. The first line and the note lines, the line of the term limit included, are always there. The first line is short: it shows at most 40 terms.
- The lines of the documents of `rules for each target` are always there too, also over the budget ([ADR 0046](adr/0046-search-with-no-target.md), amendment of 2026-12-16), with their read lines. A search keeps its lists, its lines and its rank. The new part takes no place in a list.
- The note `no document matches the query` is not in the output when a document of `rules for each target` matches.
- A query of function words only matches nothing, unless a piece of it is an exact id or key. The first list is still there.
- The same input gives the same output.

`--json` has `version`, `entries` and `paths` (both empty), `query`, `budget`, `used` and `estimated_tokens`. In place of `units`, it has the lists `always`, `summaries`, `documents` and `on_request`. Each item has `id`, `type`, `title` and `chars`. An item of `always` also has `headings`, and it has `anchor` only for an exact key. Each other item also has `anchor`, which is empty for an item with no anchor. `--json` has no key for the read line. When a section is in the part below, `--json` also has the key `matched`, after `always`. When the query has no term and no exact piece names a document of the search, `--json` has the key `note` after `query`, with the text of the note. A request with a target has no such note.

The items of `inactive documents` are in `documents`, after the active items. So, with no `--include-inactive`, `documents` holds up to 18 items: up to 15 active ones and up to 3 inactive ones, and at most 5 more of each kind that an exact piece names. The item of an inactive document, with or without `--include-inactive`, also has `status` and `successors`, in this order, after `chars`. `successors` is the list of the ids of the documents that name it in `supersedes`, and it is empty if there is none. It is the same list that a unit of `context --json` with a target gives. An item of an active document has neither field.

`used` is the number of characters of the text output after its first line.

#### The first list in short

The first list is in short when the full text of its documents is over the share of the budget of the search. The budget of the search is `--budget` or `context.budget`, and the share is the same as for a request with a target ([The share of the rules and top files](#the-share-of-the-rules-and-top-files)). In short, each item of `rules for each target` has the read line after its line and before its line of headings:

```text
- `rules/example` rule, 5852 chars: Example
  not the text: read it with `spec-dna show rules/example`
  sections: Step 00; Step 01; and 9 more
```

The lines of the first list and their read lines are never cut. When the full text of the first list fits in the share, the read lines are not there and the list is as before.

#### The rules and top files that match in a search

A document of `rules for each target` matches when the list `documents` of the same request would hold it. It has the score of its best section. It takes no place in `documents`, so `documents` does not change. This means that the document is one of the first 10, or one of the first 15 with 90% or more of the score of the 10th document. A search ranks each document of the first list alone.

The output has a new part after the first list and before `summaries`, below this line:

```text
<!-- rules and top files that match the query -->
```

The part has one section for each document that matches: the section of its anchor, or its title section when only the title section matches. The best document comes first: by score, then by id. After them come the sections of the exact keys of the first list (at most 5, by score, then by id), also when the document has a section above. A section that the part has is not repeated. Each section has its header line, its text and an empty line, as `context` serves a section. The tier in the header is `rule` for a rule and `applies` for a top file. A search with no such document has no part.

`--json` has the key `matched` after `always`: the sections of the part in their order, each with `id`, `hash`, `chars` and `text`. A search with no such section has no key `matched`.

#### The budget of a search

The budget has 3 steps:

1. The lines of the documents, as before. The lines of the first list and their read lines are never cut.
2. The sections of the part that match, in their order, each while it fits in the room that is left. A section that does not fit is not there, and a later section can fit. The comment line of the part is paid with its first section.
3. The lines of headings, with the room that is left.

### The summary of a source file: 4 rules

These 4 rules apply to a request with a code path, no document target and no `--query`, in a tree that has a roll-up document. The first rule that gives a result fills the tier `summary` ([ADR 0035](adr/0035-summaries-for-a-source-file.md), amendment of 2026-11-29). A rule gives a result when it chooses at least one summary of an area. With several `--path` values, a rule reads all the paths.

1. `applies-to`: each active summary whose `applies-to` matches a path ([The field `applies-to` of a summary](types.md#the-field-applies-to-of-a-summary)).
2. Evidence: the requirements that the `covers:` tags name, in the test files under the nearest directory of the path. Then come the summaries that rest on these requirements through their pins. The nearest directory is the first one that has such a tag, from the folder of the file up. The search never takes the root of the repository.

    The search stops after the first folder that has a package manifest (`package.json`, `Cargo.toml`, `go.mod`, `pyproject.toml`, `setup.py`, `pom.xml`, `build.gradle`, `build.gradle.kts`, `mix.exs`, `composer.json` or `Gemfile`). The test files are the files of `[evidence] tests`. A tree with `tests = []` has no tag, so this rule gives no result there. A full tag and a partial tag both count.
3. Citation: the summaries of the areas of the source documents that the plan serves, those that cite the file included ([ADR 0035](adr/0035-summaries-for-a-source-file.md)).
4. Fallback: the title section of each active `product` and `system` document with `rests-on`, and one stub line for each summary of an area. A summary of the fallback is never in full: read it with `spec-dna show`.

For rules 1 and 2, the roll-up documents that rest on a chosen summary follow it, again and again, up to `product`. Rule 3 keeps its chain: each `product` and `system` document, and the summaries above the areas. Each rule keeps the share of the tier, its fill order and its floor from above. The fallback fills its share in this order: `product`, `system`, then the stub lines of the areas by id.

A section that another tier plans, such as a citing section of a `system` document or of a summary, keeps its own tier. A title section that only the tier `more` or `linked` plans moves to the tier `summary`. `context` cuts the lines that do not fit from the end, and the line of omitted sections counts them.

The output says which rule applied, in one line after the stub lists and before the line of omitted sections:

```text
<!-- summary: evidence, tests under packages/x/src -->
```

The line has one of these forms:

- `applies-to`
- `evidence, tests under <directories>` (the nearest directories of the paths that have a tag, sorted, joined with a comma and a space)
- `citation`
- `fallback`
- `none` (no roll-up document is active)

With `--json`, the key `summary_by` has the value `applies-to`, `evidence`, `citation`, `fallback` or `none`, after `omitted` and before `units`. A request with a document target or with `--query`, and a tree with no roll-up document, have no such line and no such key. Their output does not change. `context` reads the `covers:` tags only for a request that uses these rules.

### The started change of a source file

For a request with a code path, no document target and no `--query`, `context` serves the started change that names the path ([ADR 0037](adr/0037-a-path-names-the-change-that-lists-it.md)). A started change has an `accepted` intent. It names a path in one of these cases:

- Its plan lists the path in `Files`, or in the label `Files:` of a task. The match is the match of SD913: a file, a folder with a final `/`, or a glob. `shared-paths` has no effect.
- A valid line of the section `Delta` of its spec has an id that resolves to the document at the path. Use `--path` for a document: a positional path of a document is a target.

With `--group`, a change whose intent has `areas`, none of them in the group, names no path.

`context` serves the spec, the plan and the intent of each such change in the tier `change`. The changes come by slug. In one change, the order is the spec, the plan and the intent, and each document keeps its heading order. Thus the delta and the files come first. A research document of the folder stays held. The key `context` of the layer has no effect.

The documents of the tier are in no other tier. They bring no convention, dependency, decision or linked stub, and the 4 rules of the tier `summary` do not read them. They are not in the count of the line `on-request, not served`. The line `no document cites or applies to` reads only the sections outside the tier.

The tier packs first, and it has at most a half of the budget: 4,000 of the 8,000 characters of the default. Its stub lines use at most a half of this cap. Then the tier serves the listed sections in full, in the same order, while the cap has room. In each step, the first section that does not fit stops the step.

The line of omitted sections counts each section with no line. The other sections pack in the rest of the budget. In the output, the tier comes after all other sections.

With several changes, the first slugs take the cap, and a later change can get only the note. A folder or a glob in `Files` names each file below it.

The output has the note below, after the note of the tier `summary` and before the line of omitted sections. The slugs are sorted and joined with a comma and a space. The note does not count in `used`.

```text
<!-- started change: <slug>, <slug> -->
```

With `--json`, the key `changes` is the array of the slugs, after `summary_by` or, with no `summary_by`, after `omitted`, and before `units`. Each section of the tier has `"tier":"change"`. When no section of a change fits, the key still names the change. A request that no started change names has no note and no key, and its output does not change. The same holds for a request with a document target or with `--query`.

### The system model of a source file

A project with the table `[system]` ([config.md](config.md#the-table-system)) can have a LikeC4 model of its architecture ([ADR 0063](adr/0063-the-system-model-is-a-likec4-export.md)). For each code path of a request, a target or a `--path`, that an element of the model owns, `context` adds 1 note. The element is the owner with the deepest id (the first id in order, when 2 tie). The note names the kind and the title of the element, its parent (the id without its last dotted segment), the elements that it uses and the elements that use it. A part with no item is not in the note. A list has 10 ids at most, sorted, then `... and N more`. The titles of the relations are not shown.

```text
<!-- system: shop.api.handler (component "Handler"); parent shop.api; uses shop.core, shop.db; used by shop.web -->
```

With 2 or more different paths, each note starts with its path: `<!-- system: src/a.rs: shop.api ... -->`. A path that no element owns has no note, and a path that the request names twice has 1 note. The notes come before the note of the started change, and they do not count in `used`. A line break in a title is a space, `-->` is `->` once (so `--->` gives `-->`), and `"` is `'`. Do not put a title with `-->` in a model.

With `--json`, the key `system` is an array with 1 object for each note, after `changes` and before `short`: `path`, `id`, `kind`, `title`, `parent` (`null` for a top element), `uses` and `used_by`, and the numbers `uses_more` and `used_by_more` when a list has more than 10 ids.

There is no note and no key, and the output does not change, when the configuration has no table `[system]`, when the request has no code path, when the export is stale or unreadable (`check` says why with SD651 or SD652, except in `lite`, where these codes are off), and when no element owns the path. `context` starts no program, and it never writes the export. Run `spec-dna system build` to renew it.

## show

```text
spec-dna show <id>[#<anchor>] [--reports] [--json]
spec-dna show --conventions <type>
```

`show <id>` prints a document, a section with its subsections, or one requirement, with ids and hashes. For a requirements, interface or rule document, it also prints these items:

- the number of recognized requirements (`--json`: their keys);
- the evidence of each requirement: its `verified-by` paths and the full `covers:` tags of the tests. The partial tags (`covers: partial <doc-id>#<key>`) follow after `partial:`, as in `- loans#fines: none; partial: tests/test_fines.py:1`. `--json` gives each item of `evidence` the field `sources` (the full evidence) and the field `partial` (a list of `<path>:<line>`, empty if there is none).
- the test under each full tag, in a bracket after the tag: `- loans#loan-period: tests/test_loans.py:12 [test test_period]`. A tag that stands above no test shows its reason: `[no test: no-test]` (the reasons are `no-test`, `group` and `template`). A `verified-by` source and a partial tag get no bracket.

`--reports` makes `show` read the test reports as `check --reports` does: it computes the hash of the code tree, and it reads the reports ([Test reports](test-report.md)). It changes nothing when `[evidence] reports` has no key or an empty list. The bracket of a full tag then gives the result and the case: `[passed test_period]`, `[failed test_period]`, `[skipped test_period]`, or `[passed Valves closes on timeout, by name]` for a weak bind (SD621). A tag that binds no case shows the reason: `[unbound: no-case]`, `[unbound: outside-tree]` or `[unbound: no-report]`. `--reports` with `--conventions` is a usage error (exit code 2).

With `--json`, each item of `evidence` has the field `binds`: one object for each full tag, in the order of `sources`. It is an empty list when the requirement has no full tag. The object has these fields:

| Field | Value |
| --- | --- |
| `tag` | `<path>:<line>` of the tag, the string of `sources` |
| `test` | the name of the test under the tag, or the value of `case:` (with its `*` for a wildcard). `null` for the reasons `no-test` and `group` |
| `by` | `"definition"` (the test under the tag) or `"case"` (the value of `case:`) |
| `case` | the name of the case that decides the result, as SD616 and SD617 name it. `null` with no bound case, or without `--reports` |
| `cases` | the number of bound cases. `0` without `--reports` |
| `fit` | `"file"`, `"classname"` or `"name"`. `null` with no bound case |
| `shared` | `true` also when a failed case of a second name of the test decided. `true` also when a failed or skipped case of the name, in the set or not, decided beside a weak pass ([The proof](test-report.md#the-proof)). Else `true` for a shared set: the tag proves only when each case passed |
| `result` | `"passed"`, `"failed"`, `"skipped"`, `"unbound"`, or `"not-read"` without `--reports` |
| `reason` | `null`, or one of `"no-test"`, `"group"`, `"template"`, `"no-case"`, `"long-name"`, `"outside-tree"`, `"no-report"` |

For example: `{"tag":"tests/test_loans.py:12","test":"test_period","by":"definition","case":"test_period","cases":1,"fit":"classname","shared":false,"result":"passed","reason":null}`. `check --reports --json` gives the same object for each tag, with the field `requirement` first.

`show --conventions <type>` prints the conventions for documents of the type. These are the sections of project documents that `[conventions]` in `spec-dna.toml` names. The output also gives the names of the amendment and live sections of the type. When a target of `context` is a document of that type, `context` serves the same sections first.

## outline

```text
spec-dna outline <path>... [--json]
```

`outline` prints the definitions of each code file with their line ranges. It is the map of a long file. Read the map first. Then read only the lines of the item that you need. For example, use the `offset` and `limit` of a read tool.

A path is one of these:

- A relative path with no `..` that names a file of the working tree. It starts at the root of the repository, also when you run the command in a subfolder.
- An absolute path below the root of the repository. It counts as its relative path.

A path with a symbolic link counts by the target of the link. A link to a file or a folder outside the repository gives exit code 5.

`outline` reads no document and no `spec-dna.toml`. Thus it works in each git repository, with each profile and each pin.

For a file `src/valve.rs` of 19 lines, the output is:

```text
src/valve.rs: rust, 19 lines
1-1 (header)
3-6 pub struct Valve
8-17 impl Valve
  9-11 pub fn open(&mut self)
  13-16 pub fn close(&mut self, wait: Duration)
19-19 fn main() {}
```

A range gives its first and its last line, and the first line of a file is line 1. An item of depth 1 has 2 spaces before it. `(header)` holds the lines before the first definition. The text of an item is the line that starts the definition, with no indent and no final `{`, of at most 120 characters.

In the text output, a tab in a path or in the text of an item prints as a space. Each other control character prints as an escape, such as `\n` or `\u{1b}`. The limit of 120 characters applies before this change. The JSON output keeps each character, with the escapes of JSON.

With `--json`, the output is one object: `{"files":[{"path","language","lines","items":[{"start","end","depth","kind","name","text"}],"more","note"}]}`.

| Field | Value |
| --- | --- |
| `language` | `rust`, `python`, `go`, `javascript`, `typescript`, `java`, `shell` or `yaml`. `null` for a file with a note |
| `depth` | `0` or `1` |
| `kind` | `header`, or the word of the definition. A Python function gives `def`, also with `async`. A Rust macro gives `macro_rules`. A member of a JavaScript or TypeScript class gives `method`, `get`, `set` or `field`. A member in Java gives `method` or `constructor`. `@interface` gives `interface`. A shell function gives `function`. A YAML key gives `key`, and a job gives `job` |
| `name` | The name, or `null`: for the header and for a definition with no name, such as a Go block `var (`. For an `impl` block of Rust: the type after `for`, else the type of the block |
| `text` | The text of the item. `null` for the header |
| `more` | The count of the items that the output leaves out |
| `note` | The reason for no items, or `null` |

### Languages

| Family | Extensions | Depth 0: a line with no indent | Depth 1: a line with one indent level |
| --- | --- | --- | --- |
| Rust | `.rs` | `fn`, `struct`, `enum`, `union`, `trait`, `impl`, `mod`, `type`, `const`, `static` or `macro_rules!`, after `pub` and other modifiers | The same words, in an `impl`, `trait` or `mod` block |
| Python | `.py` | `def`, `async def` or `class` | `def` or `async def`, in a class |
| Go | `.go` | `func`, `type`, `var` or `const`. A method `func (r T) Name` is of depth 0 | None |
| JavaScript and TypeScript | `.js`, `.mjs`, `.cjs`, `.jsx`, `.ts`, `.tsx` | `function`, `class`, `interface` or `enum`. `type` with a name and then `=` or `<`. `const`, `let` or `var` with a name and then `=` or `:`. Also after `export`, `export default`, `declare`, `abstract` or `async` | In a class: a method, `get`, `set`, or a field with a modifier |
| Java | `.java` | `class`, `interface`, `enum` or `record`, after its modifiers | In such a type: a method or a constructor, also a method with no body |
| Shell | `.sh`, `.bash`, `.zsh` | `name() {` or `function name {`. The forms `name ()`, `function name()` and a `{` on the next line also count | None |
| YAML | `.yml`, `.yaml` | A key. A quoted key counts | Below the key `jobs` only: a job |

### Shell and YAML

These 2 rules read lines only. They read no string and no bracket. [The ranges](#the-ranges) follow the same rules as for the other languages.

A shell function starts on a line with no indent. A function in a block has an indent, so it is not an item. The text of the item is the line with no final `{`, so `start() {` gives `start()`.

The rules skip a heredoc (`<<EOF`, `<<-EOF`, `<<'EOF'`) and its end line, so a text in it is no definition. A `<<` inside a string of the same line starts no heredoc. If the end line is not in the next 2,000 lines, the line is not a heredoc. The searches for the end lines of a file read at most 4 lines for each line of the file, and 2,000 more. Thus the work stays linear.

The rules do not see a string on many lines, so a line with no indent in it can read as a function. A `#!` line at the start of the file belongs to the header. Code with no function, after the last function, is in the range of that function.

A YAML item has the text of its key and its colon, such as `jobs:`, and never its value. Thus a value that is a secret or a long text does not reach the output. A key with an indent is not an item, with one exception: a job. The job names are the keys one level below the key `jobs` of a workflow file. They have depth 1, and their range ends at the next job.

These are not keys:

- a sequence item (a dash and a space);
- a comment;
- a document mark (`---` and `...`);
- a complex key (a question mark and a space).

A document mark is in the range of the key above it. A comment line joins the key below it only if both have the same indent. Thus a key that a person turned off with `#` at the end of a block stays in that block. Another nested key is not an item: read it by range.

### The ranges

- The comments, the doc comments, the attributes and the decorators directly above a definition belong to it.
- A definition ends before the next definition of the same or a lower depth, and before the comments and attributes of that definition. Blank lines at its end do not belong to it.
- One indent level is the smallest indent of the code in the container.
- A member ends at the end of its container at the latest. A line that only closes the container belongs to the container. A member also ends before the first line of code with a smaller indent.
- The rules skip the lines in a comment or in a string that has more than 1 line.
- Thus each line that is not blank is in a range of depth 0. When a rule does not see the start of a definition, its lines are in the definition before it. A false start splits one definition into 2 adjacent ranges.

### Files with no outline and limits

For a file type with no rule, `outline` prints the line count and a note, and the exit code is 0:

```text
config/pumps.toml: 40 lines; no outline rule for this file type; read it by ranges
```

A file with a NUL byte in its first 8 KiB gets the reason `binary file`. A file above 4 MiB gets the reason `file above 4 MiB`. With `--json`, `language` is `null` and `items` is empty.

The output gives at most 300 items for each file. A longer list ends with the line `<n> more items`. The ranges that the output prints then do not cover the last part of the file.

### outline, context and show

[`context <file>`](#context) gives the documents that cite the file: the reason for the code. `outline <file>` gives the map of the code. [`show`](#show) reads a document by its id. Run `context`, then `outline`, then read one range. `outline` reads no document, so a change of the documents does not change its output.

### What outline cannot prove

- That a range is exact. A signature on many lines, a macro that makes definitions, generated code, a minified file and code in a string can move a boundary. Check the first and the last line of a range. For example, the rule does not see a Java method when its result type is on the line before its name.
- That a list is complete. A rule reads depth 0 and depth 1 only. A field with no modifier in a JavaScript class is not an item. A test file that has only calls such as `describe` and `it` gives only `(header)`. A shell script with no function gives only `(header)`, and a YAML file that is a list gives only `(header)`.
- That an agent uses the command. The count `spec_dna_commands` of [`transcript`](transcript.md#metrics) can show it.
- That a read by range lowers the cost of a task. An agent can read many ranges. Only a measure of the reads of code files in transcripts, before and after, can show it.

`outline` has these exit codes:

| Code | Meaning |
| --- | --- |
| 0 | An outline or a note for each path |
| 2 | Usage error: no path |
| 3 | The folder is in no git repository |
| 4 | A file system error: `outline` cannot read a file |
| 5 | A path has `..`, is outside the repository, also through a link, or names no file. A folder is no file. The command then prints no outline, also for the other paths |

## new

```text
spec-dna new <type> [<id>] [--root <dir>] [--template <name>]
```

`new` writes a new document from a template ([types.md](types.md#templates)). Without `--template`, it uses the default template of the type. The place follows the layer of the type ([Place gives the type](types.md#place-gives-the-type)):

- A top file type (`product`, `system`, `terms`, `roadmap`, `questions`) takes no id. `new terms` writes `<root>/terms.md`. An id gives exit code 2.
- `new intent <slug>` writes `<root>/intent/<slug>/intent.md`. `new spec <slug>` and `new plan <slug>` write `spec.md` and `plan.md` into that folder. Without the folder, they stop with exit code 5 and write nothing.
- Another type writes `<root>/<dir>/<id>.md` in a mixed root. `<dir>` is the folder of the layer of the type, and the id is relative to it. For example, `new requirements valves/closing` writes `<root>/requirements/valves/closing.md`.
- In a root of one type, the file is `<root>/<id>.md`.
- A type that no layer has gives exit code 2. The message says to run `spec-dna layer add`.
- `new summary <area>` writes `<root>/summaries/<area>.md`, where `<area>` is a folder of the layer `requirements`, such as `valves` or `valves/drives`. It writes the front matter `rests-on` with the pins of the area: one pin for each item of the frontier, sorted by id ([Summary](types.md#summary)). The pins use the tree as it is now, with the files that git does not track yet. A project template of the type gets the pins too.

  An area with no folder gives exit code 2 and writes nothing. The message names the folder that is missing. A project with no layer that has the type `summary` gives exit code 2, and the message says to run `spec-dna layer add summaries`.
- The area of a new path is its first folder under the folder of the layer of `requirements`. If it equals a name of `areas` in lowercase ASCII and differs from it in bytes, `new` stops with exit code 2 and writes nothing. The message names the area and the name of `areas`. With an empty `areas`, `new` checks no area.

`--template <name>` selects a template. `new` reads `<dir>/<name>.md` first, where `<dir>` is `[templates] dir` ([config.md](config.md#the-table-templates)). Then it reads the embedded template of that name. For example, `new intent <slug> --template prd` writes a PRD, and `new procedure <slug> --template runbook` writes a runbook. A file in `<dir>` with the name of an embedded template replaces it, including the default template. For example, a file `madr.md` replaces the default template of `decision`.

`new` stops with exit code 2 and writes nothing in these cases:

- an unknown name
- a template of another type
- a project template with no `type` in its front matter
- a name with a path in it

`new` copies the template and makes 4 changes:

- It writes the H1 from the id. For `intent`, `spec` and `plan`, it writes the placeholder `{{The title of the change.}}` in place of a title from the slug. `check` gives SD306 until the author writes the title, and `status` shows the placeholder until then.
- It sets the first status of the type.
- It removes `was-type` from the copy.
- It removes `type:` where the place gives the type.

`new` writes no `type:` line where the place gives the type. It uses `--root <dir>`, or the first root of that single type, or the first mixed root. A type name of 0.5 is an error (exit code 2) that names the new command. For example, `new contract x` says to use `new interface`, and `new change x` says to use `new intent`.

## approve

```text
spec-dna approve <slug> intent|spec|plan|acceptance [--base <rev>] [--json]
```

`approve` is the command of a person for an approval commit. It sets the `status` line of one artifact of the change `<slug>` to its approval value. The value is `accepted` for an intent, and `approved` for a spec or a plan. Then the command commits that file alone. The commit changes the `status` line and no other byte, so it is an approval commit of the branch rule ([config.md](config.md#approval-in-the-branch)).

The command makes no check of the person: run it in a terminal of your own. The hook `protect-approvals` ([harness.md](harness.md#spec-dna-hook-protect-approvals)) denies it for an agent.

Exit code 0 means that the command made a commit. A call with `--help` or `--version` does not run the command: it prints that text and ends with 0. Each error writes `no approval commit was made:` to stderr with the cause and what to do, and `--json` then prints no object. This applies also to a usage error and to an error before the command reads a change. One error has other words, `the approval is not confirmed:`, because commits exist that the command did not make alone (step 11).

The steps, in this order. A refusal gives exit code 1, and nothing changes:

1. The pin is the version of the binary, and the project has a layer of the type `intent`. Else exit code 3. `HEAD` is on a branch: on a detached `HEAD`, a commit is on no branch, so the command refuses. End a rebase first.
2. The folder `<intent folder>/<slug>/` and the file of the artifact exist. Else exit code 5, and the message names the branch and the root of the working tree.
3. The file is tracked, and it has the same text in `HEAD`, in the index and in the working tree. Commit the text first. 2 texts are the same when git would store them as one file.

    One edit is no obstacle: the leftover of a run that a signal ended. The index has the file of `HEAD`, and the working tree differs only in the `status` value, from `draft` to the approval value. The command then continues from the text of `HEAD`. Only when no step refuses, it says so and does a new checkout of the file before it writes.
4. The status is `draft`. If it is the approval value already, the command refuses: it names the branch and `spec-dna next <slug>`.

    With `approval = "branch"`, SD910 for the file means that no approval commit of an approver set the status. In this case, commit `status: draft` of the file alone. Skip the commit hook for that commit only, and name the skip in its body. Then run `approve` again. Another status is a refusal.
5. An intent needs a valid `class`. Set the class in a commit of its own first.
6. The earlier artifact has its approval value: a spec needs an `accepted` intent. A plan needs an `approved` spec for a higher-risk change, and an `accepted` intent for a routine change.
7. With `approval = "branch"`, the e-mail of the author (`git var GIT_AUTHOR_IDENT`, so `GIT_AUTHOR_EMAIL` counts) is in `[change] approvers`. The compare ignores case. With `approval = "base"`, the command does not check the author, because the merge is the approval.
8. The command replaces the value of the `status` line in place. It keeps the indent, the quotes, a comment after the value and the line end (`\n` or `\r\n`).
9. The command writes ``spec-dna: committing `<path>`; ...`` to stderr and runs `git commit --only --quiet -m "docs: approve the <artifact> of <slug>" -- <path>`. Other staged changes stay staged and out of the commit. The command passes no `--no-verify` and no `--no-gpg-sign`, so the hooks and the signing of the person apply. git writes to the standard error of the command, and it reads the standard input of the command when that is a terminal. Thus a prompt of a hook or of the signing shows. A project whose commit rules reject this message gets exit code 4, and the person makes the commit by hand.
10. If the commit fails, the command writes the old text back and exits with code 4. The message gives the exit status of git and the folder of the hooks. With `commit.gpgsign`, it also says to run the command in a terminal or to set `GPG_TTY`.
11. When git ends with success and `HEAD` did not move, the command refuses with exit code 1. The message names the branch and the root of the working tree. The command also sets the index entry of the file to the entry of `HEAD`, and writes the old text back to the working tree. The message ends with ``; spec-dna restored `<path>` in the index and in the working tree to the text of `HEAD` ``, so the next run starts clean. When the command cannot restore the index, or cannot write the old text to the working tree, the message says which one failed. It also names the git command for the person.

    This rule applies to `approve <slug> acceptance` too.

    After the commit, `HEAD` must be one commit on the old `HEAD`, with that file alone and the text that the command wrote. CRLF and LF count the same, and so do the bytes that git stores for that text with a clean filter of the path. Else a hook changed the commit, and it gives no approval: exit code 1, with the commit left for you to read. To undo it: `git reset --soft HEAD~1`, then `git restore --staged --worktree --source=HEAD -- <path>`.

    When `HEAD` is not one commit on the old `HEAD`, a hook made another commit, and the command cannot tell which commit counts. The message starts with `the approval is not confirmed`. It names `git log <old>..HEAD` and `spec-dna check`, which shows whether the approval is valid. It gives no command that undoes a commit.

The output is ``approved <path> in <12 characters of the commit> (author <e-mail>) on branch `<branch>` ``. With `--json`: `{"slug", "artifact", "path", "status", "commit", "author"}`. `commit` is the full id.

**`approve <slug> acceptance`** is the acknowledgement of the acceptance record with `approval = "branch"`. It adds the e-mail of its author to `acknowledged-by` of `<folder>/acceptance.toml`. It commits that file alone, with the message `docs: acknowledge the acceptance record of <slug>`. A record that has a deviation needs this acknowledgement (SD934), and SD932 checks the commit. The steps, in this order. A refusal gives exit code 1, and nothing changes:

1. The pin is the version of the binary, and the project has a layer of the type `intent`. Else exit code 3. `HEAD` is on a branch, as for an artifact.
2. `approval` is `branch`. With `base`, the command refuses, because the merge of the pull request acknowledges the record there.
3. The folder `<intent folder>/<slug>/` and the file `acceptance.toml` exist. Else exit code 5, and the message names the branch and the root of the working tree.
4. The record is tracked, and it has the same text in `HEAD`, in the index and in the working tree. Commit the text first. The leftover of an ended run is no obstacle, as for an artifact. Here only the list `acknowledged-by` differs, with no entry but those of `HEAD` and the e-mail of the author.
5. The e-mail of the author is in `[change] approvers`. The compare ignores case.
6. The record reads. A record that does not read is a refusal. A record whose `acknowledged-by` list is not on one line is also a refusal.
7. The walk of the commits finds the entries that count. With no base, and the e-mail of the author in the list, the command cannot tell whether that entry counts, so it refuses. The message names the branch, the root of the working tree, `--base <rev>`, `git remote set-head origin <branch>` and `[change] base`. If the author counts and no entry is stale, it refuses: the record is already acknowledged, and `spec-dna next <slug>` gives the next step.
8. The command removes each stale entry first, in a commit of its own, `docs: clear the stale acknowledgements of the record of <slug>`. A stale entry is an entry that a later commit left behind, because that commit changed the record. The approver thus acknowledges the new text. A commit that only adds or fills a base follow-up leaves no stale entry: its carry keeps the entries ([the acknowledgement](diagnostics.md#the-acknowledgement-with-branch)). Then step 7 refuses, because the record is already acknowledged.
9. The approval commit adds the author.
10. If a commit fails, the command writes the old text back and exits with code 4. A failure of the approval commit keeps the commit that removed the stale entries. Steps 9 to 11 of the artifacts apply to each commit.

The output is ``acknowledged <path> in <12 characters of the commit> (author <e-mail>) on branch `<branch>` ``. When the author already counted and the command only removed stale entries, the line says so. With `--json`, the fields are the fields of the other artifacts. `artifact` is `acceptance`, `status` is `acknowledged`, and `commit` is the id of the last commit.

The walk needs a base (`--base <rev>`, `origin/HEAD` or `[change] base`) and a history that it can read. A walk that stops (a shallow clone, or a merge commit that merges another branch) is a refusal that names the reason and its fix. `--base` is an option of the form `acceptance` only.

The exit codes are:

- 0: the command made a commit.
- 1: a refusal, or a commit that gives no approval.
- 2: usage (the slug or the artifact name is bad, `--base` with an artifact other than `acceptance`, or an option is unknown).
- 3: configuration.
- 4: git or file error.
- 5: no folder or no file.

## accept

```text
spec-dna accept <slug> [--role <name>]... [--session <id>] [--base <rev>] [--json]
spec-dna accept <slug> --brief [--role <name>]... [--base <rev>] [--json]
spec-dna accept <slug> --follow-up [--session <id>] [--base <rev>] [--json]
spec-dna accept <slug> --follow-up --brief [--base <rev>] [--json]
```

`accept` is the command of the acceptance record. The acceptor is an agent that did not write the code of the change `<slug>`. It tries to break the change, and it writes one record in the file `acceptance.toml` in the folder of the change. The command works in each profile. The codes SD927 to SD942 decide only whether `finish` and `check` need a record ([diagnostics.md](diagnostics.md#the-acceptance-record-sd927-to-sd935) and [diagnostics.md](diagnostics.md#invariants-and-deviations-sd936-to-sd940)).

A change needs a record when all these conditions are true ([config.md](config.md#the-acceptance-record) and [config.md](config.md#the-table-owners)):

- the acceptance is on;
- its plan is new;
- `[change] acceptance-for` asks for a record, or a role of `[owners]` matches a role path of the change.

In `standard`, only a `higher-risk` change or a matched role needs a record. In `strict`, each change that has a plan needs one.

Both forms refuse (exit code 1) while one of these has an edit that `HEAD` does not have. The edit can be in the index or in the working tree:

- the folder of the change, except `acceptance.toml`;
- `spec-dna.toml`.

An untracked file in the folder counts. The message says: commit the work, then accept.

Both forms refuse (exit code 1) while an item of `Invariants` or `Deviations` is not valid. This applies to SD936, SD937, SD939, SD940 or SD942, for a code that is on. The refusal comes before any write and before the brief. SD942 is a warning, and it also stops `accept`. It means that a plan of a pin before 0.8.0 repeats a deviation id, and a record takes one entry for each id.

The acceptor edits neither the plan nor the spec, so the builder fixes the item and commits, then runs `accept` again. The message says: ``spec-dna: `<path>` has an item that is not valid (<code> at line <n>: <message>); the acceptor does not edit the plan or the spec: the builder fixes the item and commits, then run accept again``.

Both forms also refuse (exit code 1) while a code path that `scope` matches is untracked. They also refuse while such a path has an edit that `HEAD` does not have (a staged edit, an unstaged edit or a deleted file). The message says: commit or remove the path, then accept. Thus the brief is a function of the committed state. The brief, the compare of `finish` and the compare of `check` read the same files.

A path that `scope` does not match never causes a refusal. A file that is not code causes none, with one exception. When `paths` holds document paths (see `paths`, below), both forms refuse in the same way an edit of a document path that `scope` matches. The message says `document path` in place of `code path`. Both forms also refuse a change that has no `plan.md` or no `intent.md`.

**The brief** (`--brief`). The form writes no file. It prints one text that is a function of the repository state only:

1. The first line is `spec-dna-brief 2 <slug> <roles>`. `--role` can come more than once, and the command sorts the roles, with `,` between them. Without `--role`, the roles are each role of `[owners]` that matches a role path, or `acceptor` when none matches. A role is `[a-z][a-z0-9-]*`, at most 40 characters, or the exit code is 2.
2. The fixed text of the brief format 2 (about 4 KB) comes next. It holds the task of the acceptor, who is also the reviewer, and the rules of the record. A record of format 1 has the brief format 1, and the check still computes it for an entry of such a record. The fixed text holds these items:
    - the 3 passes of the review (bugs, security and compliance);
    - the meaning of the severities `blocker` and `note`;
    - the rule of the shell (start each shell call with the `cd '<root>' &&` of the prompt, and stop when the `cd` fails);
    - the rule of the commit of the record (commit `acceptance.toml` alone: it is no approval commit);
    - the most bytes of the record: the value of `[change] max-record-bytes`, with a comma between each group of 3 digits (`at most 16,384 bytes` by default). The check makes the brief of an entry again with the configuration of the commit that added the entry, so a later change of the key in a commit that comes after it does not change that brief. A rebase of the branch over a commit that raises the key changes the configuration at the commit of the entry, so SD928 then reports the brief of the entry: accept again. The brief format 1 always names 16,384 bytes.
3. The files `intent.md`, `spec.md` (if it exists) and `plan.md` of the folder, whole, as `HEAD` has them. Each starts with a line `=== <file> ===`.
4. `scope`, `paths` and `tree`, as the record writes them (see below). For a change of documents only, `=== paths ===` lists the documents in place of `none`. The sections `invariants` (only with `[change] invariants`), `deviations` and `roles` follow when they have an item.

    `roles` lists the roles of `[owners]` that match `paths`, so a glob of `[owners]` for documents can name a role there. The need of a role (SD933) reads the code paths of the diff only. An item of `invariants` is `<doc-id>#<key>@<hash>`: the acceptor reads the rule with `spec-dna show <doc-id>#<key>`. An item of `deviations` is `<id> (<kind>): <text>`. An item that is not valid is not listed: SD936 and SD939 report it.
5. The last line is `brief <hash>`: the first 8 bytes of SHA-256 of the text before it, as 16 hexadecimal digits. The hash covers the bytes, so an edit of the spacing of a file changes it.

    **The room of the acceptor** ([ADR 0056](adr/0056-a-warning-when-a-record-has-little-room.md)). The brief and its hash do not change. `--brief` also counts the skeleton that `accept` would write for the first entry, with the session `unknown` and with its `[[proof]]` entries (`--brief` reads the test reports for them, as `accept` does; a report that cannot be read gives no proof entry in the count). When the skeleton leaves under a quarter of `[change] max-record-bytes` (4,095 bytes or fewer at the default of 16,384), the command writes one line on stderr that starts with `warning:`. The line gives the bytes of the skeleton, the limit, the bytes that are left and the largest part (`paths`, the invariants, the deviations or the other lines). It names the key and says that the key raises the limit up to 65,536 bytes, in a change of its own. At 65,536 bytes it says that the limit is at its ceiling. With `--json`, the object also has the key `warning` with the same text, and only when there is a warning. The skeleton keeps all its parts: SD929 compares the hash of `paths` with the tree, and SD938 compares the text of each deviation with the plan. The count is for the first entry of a record, and it is an estimate: a longer session id takes more bytes, and a shorter one fewer. A record that has an entry already is bigger than the count.

The builder does not paste the brief. The item `review` of `next` gives the prompt line `cd '<root>' && spec-dna accept <slug> --brief` ([next](#next)), and the builder adds no word of its own. The acceptor runs that command and reads the brief as its output. The acceptor copies the hash of the last line into `brief` of its entry. The hash makes the input of the acceptor recomputable. It does not show that the acceptor got the text, because anyone can compute the brief.

**The follow-up** (`--follow-up`). A fix of a note after the record needs no full run, and neither does an edit of the base to a listed path. Each needs a follow-up: a short check by an agent that did not write the fix. The follow-up binds the new tree of `paths`. A follow-up has one of 2 kinds, and the command selects the kind. It has no option for it.

- A base follow-up checks the edit of the base commits to a listed path. The command gives it when the conditions B1 to B7 of the base follow-up (below) are true. The agent reads the diff of the base and runs the commands of the tie.
- A note follow-up checks the fix of a note. The command gives it in each other case, with the rules of 0.9.1. The agent reads the diff of the fix against the requirements of the change, and it runs `Proof`.

**The note follow-up**:

- `accept <slug> --follow-up --brief` prints the follow-up brief. Its first line is `spec-dna-follow-up 2 <slug>`. The last line is `brief <hash>`. Between them, these items come in this order:
  - a fixed text of about 1 KB;
  - the delta lines of the spec (the section `Delta`);
  - the items of `Invariants` (only with `[change] invariants = true`) and `Deviations`;
  - the section `Proof` of the plan;
  - the open notes (number, path, line and text);
  - the 2 trees (`from` the last link and `to` the code now);
  - the part `=== fix ===`;
  - the part `=== diff ===`.
- The part `=== fix ===` has one line `<path> <old mode> <old id> <new mode> <new id>` for each path of the diff of the fix (`absent absent` for a side that the tree lacks).
- The part `=== diff ===` is the output of `git diff` with fixed options. The command turns off the configuration of the user, so a local `diff.algorithm` or an external diff does not change it.
- The hash covers each byte before the line `=== diff ===`. Thus the part `=== fix ===` binds the content. Another version of git can print another diff, and it gives no false SD928.
- `accept <slug> --follow-up [--session <id>]` adds a `[[follow-up]]` entry at the end of the record, with these values:
  - `tree`: the command computes it;
  - `closes`: each open note;
  - `brief`, `result` and `text`: `pending`;
  - `session`: the value of `--session`, or `unknown`;
  - `agent`: `unknown`.

  The agent keeps in `closes` each note that the diff fixes, at least one, and removes the others. `--role` is a usage error with this form.
- A note follow-up refuses in both forms (exit code 1), and the message names a full run, in these cases:
  - the change has no record (the message is ``the change `<slug>` has no record; run `spec-dna accept <slug> --brief` for a full run``);
  - the record does not read, has no open note, or says `rejected`;
  - the diff of the fix is empty, or it changes no `path` of an open note;
  - the diff of the chain has more than 16384 bytes;
  - a path of the diff of the fix is a binary file (`git diff --numstat` prints `-`);
  - the diff of the change has a code path in `scope` that `paths` does not list;
  - the last link is not committed.
- The base and the branch can both change a listed file. Then a record with no open note, and a diff with no path of an open note, have another message in place of those 2. It is ``the base and the branch both changed `<path>`, so a full acceptance is due``.
- `accept` gives 1 refusal for each run, so another refusal of this list can come before this message. Both forms also refuse the edits that every form refuses. These are edits of the folder of the change or of `spec-dna.toml`. A code path in `scope` with an edit that `HEAD` does not have is one too.
- The chain, for both kinds. Its links are the record, then each follow-up in the order of the file. The commit of a link is the adding commit of its entry.

  The diff of the fix of follow-up N compares 2 trees. They are the tree of the commit of link N-1 and the tree of the commit of follow-up N. It is the set of paths of `paths` whose entry (mode and object id) differs between these trees.

  The budget of 16384 bytes is for the text of the diff over `paths` from the commit of the record to the head. It is for the whole chain, so more notes do not buy more diff. The base follow-ups use the same budget.
- With `--json`, for both kinds: `--follow-up --brief --json` gives `{"slug", "brief", "text", "kind"}`, and `--follow-up --json` gives `{"slug", "path", "follow_up", "session", "kind"}`. `kind` is `note` or `base`. For a base follow-up, `--follow-up --json` also has `"carried"`, an array of e-mails, after `kind`.
- A fix of a Markdown file that `paths` does not list changes no tree. Thus it needs no follow-up, and its note stays open in the record.

**The base follow-up**. A base commit can change a line of a listed file, also far from the work. The record is then stale (SD929), and a full run costs more than the edit. A base follow-up is a short check of the base diff only.

It needs each of the conditions B1 to B7. B1 and B2 select the kind. A failure of B3 to B7 is a refusal, and the command does not give a note follow-up.

- B1. The record reads, has `format = 2` and the slug of the change, and does not say `rejected`.
- B2. SD929 reports the record with one reason only: ``the base changed `<path>` after the acceptance`` ([the record of merged work](diagnostics.md#the-record-of-merged-work)). With another reason, the command checks the rules of a note follow-up. It refuses when no commit of the branch holds the tree of the record. This occurs after a rebase, or when the base holds the record already. A record that the relief of merged work keeps fresh needs no follow-up, and the message says so.
- B3. The last link of the chain is a commit of the branch, and it is committed. The record has no follow-up with the value `pending`. The brief form ignores such an entry.
- B4. The fix is not empty, and each path of it is a base path (rule C2 below). The fix is the set of listed paths whose entry differs between the last link and the tree now.
- B5. No path of the fix is a binary file.
- B6. The chain has at most 3 base follow-ups, and the diff of the whole chain has at most 16384 bytes. The number 3 is a judgment, not a measurement.
- B7. The diff of the branch has no code path that `scope` matches and `paths` does not list. The same holds for a changed file that `Files` lists only as a bare name, with the message of a note follow-up. Both checks read the diff of the branch, as SD929 does, so a base commit to another path of `scope` is no refusal. A base follow-up also refuses each edit that every form of `accept` refuses.

A refusal has exit code 1. Most messages end with ``; a follow-up cannot check this: delete the record, commit, and accept again with a full run (`spec-dna accept <slug> --brief`)``. The text before that ending is:

- B1: `` `<record>` does not read (<error>) ``, `` `<record>` is not a record of format 2 for `<slug>` `` and `` `<record>` says `rejected` ``. `<record>` is the path of the file.
- B2: `no commit of the branch holds the tree of the record (for example after a rebase)`, or `no commit of the branch holds the tree of the record (the base holds the record already: it merged with the work, and a base follow-up needs the record on the branch)`.
- B3: `the last link of the chain is a commit of the base, and a base follow-up needs a commit of the branch`.
- B4: ``the diff of the fix is empty: no code path of `paths` changed since the last link``, or `` `<path>` has another entry than the base at the last link or in the tree now, so the fix is no diff of the base ``.
- B5: ``the diff of the fix has the binary file `<path>`, and the budget measures text``.
- B6: `` `<record>` has <n> base follow-ups, and a chain has at most 3 ``, or `the diff of the chain has <n> bytes, more than 16384 bytes for the whole chain`.
- B7: ``the diff of the change has the code path `<path>`, which `scope` matches and `paths` does not list``.
- These messages name no full run. ``no lifecycle base is known, so the fix cannot be compared with the record; give `--base` ``. `` `<record>` is fresh for `finish`: the base only added lines to a path that it lists, so it needs no follow-up ``. `` `<record>` has a follow-up with the value `pending`; fill it in and commit it, or delete the entry ``. ``the last link of the chain is not committed; commit `<record>`, then run the follow-up``. A change with no record gives ``the change `<slug>` has no record; run `spec-dna accept <slug> --brief` for a full run``.

The base follow-up brief:

- `accept <slug> --follow-up --brief` prints the base follow-up brief. Its first line is `spec-dna-base-follow-up 1 <slug>`. A fixed text of about 1 KB follows. The last line is `brief <hash>`.
- The parts come in this order:
  - `=== delta ===` has the section `Delta` of the spec, or `none`.
  - `=== invariants ===` comes only with `[change] invariants = true` and an item in the spec, and `=== deviations ===` only when the plan has an item.
  - `=== proof ===` has the commands of the tie, or the optional text (below).
  - `=== trees ===` has `from <the tree of the last link>` and `to <the tree now>`.
  - `=== fix ===` has one line `<path> <old mode> <old id> <new mode> <new id>` for each path of the fix.
  - `=== diff ===` is the diff of the fix, with the fixed options of the note brief.
  - `=== base ===` lists the commits of the base that changed a path of the fix since the last link.
- By default, without the key `[change] invariants = true`, the brief holds no invariant, also when the spec has the section `Invariants`. This is so although the fixed text names the invariants.
- `=== base ===` has at most 20 commits of 12 characters, newest first, then `and <n> more`. It has `none` when git finds no commit. It lists no merge commit. The commits lie between 2 merge bases with the lifecycle base, so the list has no commit of the branch.
- The hash covers each byte before `=== diff ===`. The 2 parts that git prints are not in the hash, so another version of git gives no false SD928. The brief has no part for the notes and no part for the work. A commit of the work in the hash would change it when the base moves. The fixed text says that `spec-dna next <slug>` names that commit (`since <commit>`).
- The fixed text tells the agent to run each command of the part `=== proof ===`, and to run `spec-dna accept <slug> --follow-up --session "<your session id>"`. It tells the agent to read the whole diff against the delta, the invariants and the deviations, and to commit `acceptance.toml` alone. The agent sets `result` to `rejected` when a hunk breaks a line of the delta or an invariant. It does the same when a hunk makes a deviation false, or when a command fails. Else the result is `accepted`, also when a hunk changes a line of the work and breaks nothing. The agent names such a hunk in `text`.

The tie of the proof:

- A task of `Order` ties a path of the fix when an item of its `Files:` matches the path. A leading `./` does not count. A skipped task and a duplicate task tie no path.
- A tie has a command when the `Verify:` of the task has a code span that is a command. A code span is a command only if it has white space or starts with `./`. A name, such as `pump_limit`, is no command. A span whose second word is `=`, such as `k3 = 2`, shows a value, and it is no command too.
- When each path of the fix has a tie with a command, the part `=== proof ===` lists the commands. It gives one command on each line, in the order of the plan, and each command once: `` `<command>` (task <id>: `<path>`) ``. `<path>` is the first path of the fix that the task ties.
- Else the part says ``optional: no task of `Order` ties `<path>` to a command in `Verify:`; read each command of `Proof` below before you run it``. Then it has the section `Proof` of the plan, or `none`. `<path>` is the first path with no tie. The agent reads each command before it runs one.
- The agent of the follow-up runs the commands, and the builder runs none. `next` names the same commands in the item of the proof ([next](#next)).

The entry:

- `accept <slug> --follow-up [--session <id>]` adds one `[[follow-up]]` entry at the end of the record. For a base follow-up, the keys come in this order: `kind`, `brief`, `session`, `agent`, `tree`, `closes`, `carried`, `result` and `text`.
- `kind` is `"base"`, and `closes` is `[]`. `brief`, `result` and `text` are `pending`. `session`, `agent` and `tree` are as for a note entry.
- `carried` lists the entries of `acknowledged-by` that the walk of the head counts ([the acknowledgement](diagnostics.md#the-acknowledgement-with-branch)). It is `[]` with `approval = "base"`, with no base, and where the walk cannot run (a shallow clone). The brief form runs no walk.
- The entry keeps `acknowledged-by`. A note follow-up and a second acceptor clear it.
- The agent copies the hash of the last line of the brief into `brief`, and it writes `result` and `text`. It changes no other key, and it commits the record alone. The commit is no approval commit.
- The command prints `wrote <path>`, then `follow-up: <n>`, then a line `next:` that gives these steps. The line for a note follow-up also asks to keep in `closes` each note that the diff fixes.

A base follow-up checks less than a full acceptance. [What a base follow-up does not prove](diagnostics.md#what-a-base-follow-up-does-not-prove) lists the difference.

**The skeleton** (no `--brief`). The command writes `<folder>/acceptance.toml` with the computed fields, one `[[acceptor]]` entry and one `[[proof]]` entry for each requirement that the change adds or changes. It also writes one `[[invariant]]` entry for each valid item of `Invariants` of the spec (only with `[change] invariants`). It writes one `[[deviation]]` entry for each valid item of `Deviations` of the plan.

The acceptor fills in the rest. The file has no `acknowledged-by` entry. The record has `format = 2`:

```toml
format = 2
change = "sensor-timeout"
# the plan scope and [change] shared-paths, with no entry of paths
scope = ["src/valves/**"]
# the code paths of the diff in scope (or document paths: see below)
paths = ["src/sensors.rs", "tests/test_valves.py"]
# the hash of the content of paths
tree = "3f2a9c1b7e0d4a11"
result = "pending"                                                    # accepted or rejected
acknowledged-by = []

[[acceptor]]
# the sorted role names of the entry: the roles of [owners] that match, or "acceptor"
roles = ["acceptor"]
brief = "pending"                # the hash on the last line of the brief
session = "6c0e2f1a"             # a claim: the value of --session, or "unknown"
agent = "unknown"                # a claim: the agent id of a subagent, or "unknown"
result = "pending"

[[proof]]
requirement = "requirements/valves/closing#sensor-timeout"
state = "tagged"                 # reliable, passed-once, verified, tagged, owed or none
count = 0                        # the number of the bound cases that passed
hash = "6394ce7293274888"        # the hash of their names; the value here is the hash of no name

[[invariant]]                    # one for each item of Invariants, with [change] invariants
id = "rules/safety#valve-closed-on-fault@a1b2c3d4e5f60718"
answer = "pending"               # held, not-affected or violated; the last 2 need a reason

[[deviation]]                    # one for each item of Deviations
id = "d1"
kind = "plan"                    # plan or spec
text = "The timeout check moved to `src/sensors.rs`."
verdict = "pending"              # accepted or rejected

[[attempt]]                      # the acceptor adds these
acceptor = 1                     # the number of its [[acceptor]] entry, from 1
text = "Sent a NaN value after the timeout."
outcome = "held"                 # held or broke

[[finding]]
acceptor = 1
severity = "note"                # blocker or note
path = "src/valves.rs"
line = 88                        # optional
text = "The constant TIMEOUT has no unit in its name."
```

- `scope` is a sorted list. It holds the paths and globs of the plan and the globs of `[change] shared-paths`. The paths and globs of the plan are the items of `Files` and the `Files:` of the tasks, as SD913 reads them. A code span of the plan is in `scope` only if it has no white space and contains a `/`, a `.` or a `*`. A word in a code span, such as `next`, is not a path. `scope` does not hold an entry that `paths` lists, so the record holds each path once. A record of 0.9.3 or 0.10.0 holds such entries, and stays valid and fresh. `accept` does not add an acceptor to it: delete it and accept again ([ADR 0054](adr/0054-a-record-for-a-large-change.md)).

  A bare name with none of these characters, such as `Makefile` or `LICENSE`, is not in `scope`. The reason is that `scope` is a function of the plan text alone, and no file on the disk changes it. To put such a file in `scope`, write it in `Files` with a `/` (the form `./Makefile` works), or add it to `[change] shared-paths`.

  `accept` refuses (exit code 1) when the plan lists only such names, so `scope` would be empty. It also refuses when a changed code file is in `Files` only as such a name. The message names the 2 ways out.
- `paths` is the list of the paths of the change that `scope` matches, sorted, with no duplicate. `accept` makes it in 4 steps, and it stops at the first step that gives a path:
  1. The code paths of the diff of the change against the base. A code path is a path of the code tree ([config.md](config.md#test-reports)). A deleted code path stays in the list. Another open change does not change the list, because only the paths of `scope` count. The base is the merge base of `--base` (default: `origin/HEAD`, then `[change] base`) and `HEAD`.
  2. The diff can have no such path, as in a pull request after the code merged. Then this step gives the code paths that changed since the first parent of the commit that added the plan. For a root commit, the empty tree takes the place of that parent. Thus a squash commit or a root commit that holds the plan and the code gives its code. The tree of the base can have `plan.md`. Then that commit is the newest commit of the first-parent line of the base that adds it ([the record of merged work](diagnostics.md#the-record-of-merged-work)).
  3. When these 2 steps give no path, the document paths of the diff.
  4. When step 3 gives no path, the document paths that changed since the same commit as in step 2.

  A document path is a path that the code tree excludes only because a glob of `[evidence] tree-exclude` matches it. A path under `.spec-dna/`, a path in a folder of the `intent` layer, a tool file and a test report are no document paths. Steps 3 and 4 also exclude each document that `finish` writes:

  - the document of each line of the delta of the spec;
  - each roll-up document;
  - each generated index.

  Thus the record is not stale after `finish`. A delta line whose document is not in the tree yet excludes no path, because such a document is not in the diff before `finish`.

  A change with no code path can thus have `paths = []`. In that case, its only documents are documents that `finish` writes, or tool files such as `AGENTS.md`, `CLAUDE.md`, `REVIEW.md` and `.claude/settings.json`. When a task of its plan has `Files:` with a path, such a record gives SD928. Write `Files: none` in each task of the plan. When only the row `watch` proposes `higher-risk`, the field `implements` can lift SD917, and the class can stay `routine` ([types.md](types.md#fields-of-an-intent)).

  `paths` holds code paths only, or document paths only. A change with code and documents lists the code. A record of step 1 or 2 has the same bytes as in 0.8.2.
- `tree` is the hash of the content of `paths` only. It has one line `<mode> <object id>\t<path>` for each path, or `absent\t<path>` for a path that the tree does not have. An edit of a path of `paths` changes the hash. A Markdown edit that `paths` does not list, and a change to another path, change nothing.

  A document path gets its entry from the same reader as a code path. This reader uses the git index. Where the file on disk differs from the index, it uses the object id of the file on disk. `check --staged` reads the index alone. The filter of the code tree does not apply to a document path.
- `[[proof]]` lists the requirements that the change adds or changes (the requirements of SD916), with their proof state ([config.md](config.md#proof-levels-and-the-proof-debt)). Each entry holds the `count` of the different names of the bound cases that passed in at least one report, for each full tag of the requirement, and one `hash` of those names ([ADR 0059](adr/0059-proof-entries-hold-a-count-and-a-hash.md)). A parametrized test with 3 cases gives a count of 3. A rerun that repeats some cases, a second report of the same cases and the order of the reports change nothing, and 2 bound cases with one name count once. The entry does not hold the names, so for one requirement and one state its size grows only with the digits of the count. The hash is the first 8 bytes of SHA-256 over the line `spec-dna-cases 1` and one line `<n>:<name>` for each name, sorted by bytes, where `<n>` is the length of the name in bytes. The names are in the test reports. A record of the older form lists the names in `cases`: the reader accepts that form and reads it as before, and the archive keeps its bytes. An entry with `cases` and also `count` or `hash`, or with only one of `count` and `hash`, gives SD928. `check --reports` compares the count and the hash with the cases that the tree binds now ([SD944](diagnostics.md#the-drift-of-the-proof-sd944), a warning). To record the new cases, delete the record, commit, and run `spec-dna accept <slug> --brief` again. 0.10.4 does not read the new form: SD928 of 0.10.4 names the unknown key `count`, so a tree that pins 0.10.4 cannot read a record of 0.11.0. Run the pinned 0.10.4 only on trees that hold records of the old form, or upgrade. A requirement that is not in the tree yet, such as the target of an `ADD` line, has the state of its `covers:` tags. A change with no delta lists the requirements whose hash differs from the base.
- `[[invariant]]` and `[[deviation]]` start with the value `pending`. The `id` of an invariant is the item of the spec, with its hash. The `text` of a deviation is the text of the plan item with each run of white space as one space. SD938 reports an item that the record does not answer, with the same pin or the same text. An answer `violated` or a verdict `rejected` with `result = "accepted"` is SD928. A second run adds no second entry for an item.
- With `--session`, `session` is the value. Without it, or with an empty value, it is `unknown`. `agent` is always `unknown`, also in a follow-up entry: no tool gives a subagent its agent id, so the command has no `--agent` option. `transcript --cost` ties an acceptor entry and a follow-up entry to the change by their `session` ([transcript.md](transcript.md#changes)).
- A second run adds one `[[acceptor]]` entry, with the same roles or others, and keeps each other byte of the file. With the reports, it first prints one `note:` line on stderr for each requirement whose `[[proof]]` entry differs from the cases that the tree binds now (SD944; it prints none where SD944 is off for the project and for each root). It keeps the old `[[proof]]` entries: a second run does not clear the drift. A record of format 1 gets no new entry: the command refuses, and the message says to delete the record and accept again. It prints `acceptor: <n>`: write this number as `acceptor` in each of your attempts and findings.
- If the code changed since the record (the `scope`, the `paths` or the `tree` differ), the command refuses: delete the record and accept again. An uncommitted `acceptance.toml` alone is no refusal.
- The compare of `accept` is exact. A record of [merged work](diagnostics.md#the-record-of-merged-work) can be fresh for `finish` after a base commit changed a listed path. `accept` then still refuses a second entry. The message says that the record is fresh for `finish`, and that a new entry needs a new record.

A valid record has these rules (SD928):

- The file is TOML with `format = 2`, no unknown key and at most the bytes of `[change] max-record-bytes` (default 16,384, at most 65,536; [config.md](config.md)). If the skeleton or the record with a new `[[acceptor]]` entry would be longer, `accept` refuses. It names the largest part with its size (`paths`, the invariants, the deviations or the other lines), and the fix for that part. If the record with a new `[[follow-up]]` entry would be longer, `accept --follow-up` refuses with ``the record `<path>` would have <n> bytes, and a record has at most <limit> bytes``. Under 65,536, each of these messages also names the key.
- `change` is the slug, and `tree` has 16 hexadecimal digits.
- `scope` or `paths` is not empty when the plan has a path in `Files`.
- `paths` is sorted, has no duplicate, and holds code paths only, or document paths only. A record with both gives the message ``"`paths` mixes code paths and document paths: `<code path>` and `<document path>`"``, with the first path of each kind. A path that is neither keeps the message "`paths` lists `<path>`, which is not a code path". `paths` is not empty when a task of the plan has `Files:` with a path. A record of 0.8.2 with `paths = []` and `Files: none` in each task stays valid.
- No value is `pending`.
- Each `[[invariant]]` has its own `id`, and each `[[deviation]]` has its own `id`. The message names a repeated id.
- Each `[[acceptor]]` has `brief`, `session`, `agent` and `roles`: a sorted list of 1 or more role names, with no duplicate.
- Each `[[attempt]]` and `[[finding]]` names the number of an `[[acceptor]]` entry, and each acceptor has at least one attempt.
- A `not-affected` or `violated` answer has a `reason`.
- Each finding has a path from the root and a text. Its severity is `blocker` or `note`. A `blocker` does one of these:
  - breaks a requirement, a delta line, an invariant, a rule of the project or a command of `Proof`;
  - loses data;
  - opens a security hole.

  A `note` is each other finding.
- The top `result` is `accepted` only when all these conditions are true:
  - each acceptor accepted;
  - no finding is a `blocker`;
  - no invariant is `violated`;
  - no deviation is `rejected`;
  - no follow-up is `rejected`.
- The top `result` is `rejected` only for one of these reasons:
  - a `blocker`;
  - an acceptor entry that says `rejected`;
  - a `violated` invariant;
  - a `rejected` deviation;
  - a `rejected` follow-up.

  A note never gives `rejected`. An acceptor entry says `rejected` only when it has a `blocker` of its own or the record has one of the other reasons.
- A `[[follow-up]]` entry has these items:
  - a `brief` and a `tree` of 16 hexadecimal digits;
  - a `session` and an `agent`;
  - a list `closes` of numbers from 1;
  - a `result` (`accepted` or `rejected`);
  - a `text`.

  The optional key `kind` is `note` or `base`, and no key means `note`. A note entry has no `carried`. A base entry has `carried`, a list of strings that can be empty, and `closes = []`.
- The chain of the follow-ups follows these rules, where the diff adds or changes the record and in `finish` step 5.2 (SD928):
  - For a note entry, `closes` names 1 or more findings of the severity `note`, and no note 2 times in the chain. The diff of the fix changes the `path` of 1 or more of them.
  - The tree of the commit of link N-1, over `paths`, has the hash `tree` of link N-1. The tree of the commit of follow-up N has the hash `tree` of follow-up N.
  - The diff of the chain up to follow-up N has at most 16384 bytes. No path of a diff of a fix is a binary file.
  - The `brief` of follow-up N is the follow-up brief that the tree of its commit gives. For a base entry, it is the base follow-up brief.
  - The tool does not compare again a follow-up that the record of the base already has. Such a follow-up takes the commit of the lifecycle base.
  - The tool does not limit the diff to the paths of the notes. The agent reads the whole diff, and it sets `rejected` when the diff does more than fix the notes of `closes`.
- A base entry follows 4 more rules (SD928):
  - C1: the 2 rules of the notes (`closes` and the path of a note) do not apply to it.
  - C2: each path of its fix is a base path. L is the commit of link N-1, and C is the adding commit of the entry. For each path of the fix, 3 facts are true:
    - the entry of the path at L is its entry at the merge base of L and the lifecycle base;
    - the entry at C is its entry at the merge base of C and the lifecycle base;
    - the 2 entries of the merge bases differ.

    Thus the branch had the version of the base at both links, and the fix is a diff of the base. The rule compares entries and reads no diff. The entry also breaks the rule when L or C has 2 or more merge bases with the lifecycle base, and when the base holds L or C. The message is ``follow-up <n>: `<path>` has at its commit another entry than the base that the commit holds, so the fix is no diff of the base; remove the entry, and accept again with a full run``.
  - C3: the chain has at most 3 base entries. The message is ``the chain has <n> base follow-ups, and a chain has at most 3; remove the entry, and accept again with a full run``.
  - C4: the rules of a note entry for the trees of the 2 links, for the binary file and for the budget of the chain. The budget is one for the notes and the base entries together.
- A follow-up with the result `rejected` makes the top `result` `rejected`.
- A record of format 1 in the folder of a change is not valid. The message says that format 1 is the format of the pre-release of 0.8.0, and to delete the record, commit, and accept again. An archive file of format 1 stays as it is: it is read, and no rule of format 2 applies to it.

No other table is valid.

The output of the skeleton form is `wrote <path>`, then `acceptor: <n>`, then a line `next:`. With `--json`: `{"slug", "path", "acceptor", "roles", "session", "created"}`. With `--brief --json`: `{"slug", "roles", "brief", "text"}`, where `brief` is the hash. The field `roles` is an array of strings: the sorted roles of the entry.

What the record does not prove. `session` and `agent` are claims, so the record cannot show that the acceptor is not the builder. It cannot show that the acceptor read the brief, or that it tried hard. The table `[[proof]]` is a snapshot of the proof states when `accept` ran: no check compares the states with the proof states at `finish`. SD944 compares the count and the hash of the cases, as a warning ([diagnostics.md](diagnostics.md#the-drift-of-the-proof-sd944)). The trust comes from the person who acknowledges the record and from the evals of the skill.

The exit codes are:

- 0: written or printed.
- 1: a refusal (an edit that `HEAD` does not have, no `plan.md` or `intent.md`, or changed code).
- 2: usage (a bad slug or role, `--session` with `--brief`).
- 3: configuration or a different version pin.
- 4: git or file error.
- 5: no folder for the slug.

## next

```text
spec-dna next <slug> [--base <rev>]
```

`next` prints the checklist to the next gate of the change `<slug>`, the folder `<intent folder>/<slug>/`. The first 2 lines give the change, its class, its stage and its base. An intent with no valid class (the field is absent, empty or invalid) has no class: the first line then says `(class not set)`.

The other lines are the checklist, at most 10. Each line says done (`[x]`) or open (`[ ]`), and ends with `[skill: <name>]`. The last line is the edit or the command that ends the stage, for example ``set `status: accepted` in docs/intent/dose-limit/intent.md``. The output has at most 12 lines. The note of the roll-up, the note of an old plan and the note of the proposal (below) are one more line each.

```text
change dose-limit (routine), stage build
base 3f2a9c1b7e0d
[x] the intent is accepted [skill: brainstorm]
[x] the plan is approved [skill: write-plan]
[ ] tasks of `Order`: 1 of 3 done [skill: execute]
[ ] task t2: Close the valve. Files: `src/valve.py`. Verify: `pytest` [skill: execute]
[ ] change a file that `Files` of docs/intent/dose-limit/plan.md lists: none differs from the base [skill: execute]
```

### Stages

A change has no stage field. The stage is the first row of this table that matches. [Stage derivation](dev/0.6.0.md#stage-derivation) gives the reason for each row.

| Stage | The change is in this stage when | The last line of `next` |
| --- | --- | --- |
| `closed` | `intent.md` is `closed` | Run `spec-dna finish <slug>` |
| `plan` | `intent.md` is absent, or its status is not `accepted`, or its `class` is not set | Set `status: accepted` in `intent.md`, or write the `class` |
| `design` | The class is `higher-risk`, and `spec.md` is absent or not `approved` | Set `status: approved` in `spec.md` |
| `build` | `plan.md` is absent or not `approved`. Or no file of `Files` differs from the base (and the work is not in the base already, see below). Or a task of `Order` is open. An open task is not `[x]`, has no reason in `Skip:`, and does not close with `finish`. A plan that lists no files has no test of the diff, so only an open task keeps it in `build` | Set `status: approved` in `plan.md`, change a file of `Files`, or do the next open task |
| `test` | A requirement that the change adds or changes has no full evidence | Add a `covers:` tag in a test file |
| `deploy` | Each such requirement has evidence | Run `spec-dna finish <slug>` |

- In the stage `deploy`, `next` has one item `review` before `finish`. For a change that needs an acceptance record ([accept](#accept)), it is the record item, with the skill `review`. For another change, `next` names the review of 0.7.1, or the optional review of merged work (below). A change can have an old plan, and it would need a record if the plan were new. Such a change has the review of 0.7.1 and the note of an old plan (below).
- A change needs a record when 3 conditions hold, as in `finish` and `check`.
  - The acceptance is on (not in the profile `lite`).
  - `[change] acceptance-for` asks for a record (in `standard`, only a `higher-risk` change), or a role of `[owners]` matches a role path of the change.
  - The plan is new. A plan that a pin before 0.8.0 added, or a repository with no lifecycle base, has no item.
- The record item is open (`[ ]`) while the folder of the change has no record. Its text is the prompt of the acceptor: ``start one agent `acceptor` with the prompt `cd '<root>' && spec-dna accept <slug> --brief`, and add no word; it writes and commits the record``.
  - `<root>` is the absolute root of the repository where `next` runs. It is one shell word in single quotes (a `'` in the root becomes `'\''`).
  - The builder writes about 80 bytes and no word of the brief. The acceptor runs the command and reads the brief as its output.
  - The harness writes no agent `acceptor` at the level `none`, and in `lite` with a rule that turns on the group `acceptance`. The text then says "one agent that did not build the change".
  - A fix of a path of an open note makes the record stale. If `accept --follow-up` does not refuse, the item says ``the record is stale after a fix of an open note: start one agent `acceptor` with the prompt `cd '<root>' && spec-dna accept <slug> --follow-up --brief`, and add no word; it writes and commits the follow-up``.
  - An item of `Invariants` or `Deviations` can be not valid (SD936, SD937, SD939, SD940 or SD942, for a code that is on). Then the item names the builder before the acceptor: ``the plan of the change `<slug>` has an item that is not valid (<code> at <path>:<line>: <message>); the builder fixes it and commits, and then starts the acceptor``. The word is `spec` for an item of the spec.
  - With an edit that `HEAD` does not have, the item says to commit the work, names the paths, then says to run `next` again. It reads the same refusal as `accept` (the folder of the change, `spec-dna.toml`, and a code path in `scope`). This applies also when the folder has no record. The item prints no prompt line before the commit. After another code edit, it names a full run.
- A record can be stale because of the base: the base changed each path that differs ([the record of merged work](diagnostics.md#the-record-of-merged-work)). The item depends on `accept <slug> --follow-up --brief`:
  - If the command gives a base follow-up and does not refuse, the item says ``the record `<record>` is stale, because the base changed `<path>` after the acceptance (<commits>): start <who> with the prompt `cd '<root>' && spec-dna accept <slug> --follow-up --brief`, and add no word; it checks the diff of the base and commits a base follow-up``. The item of the proof then names the commands of the tie (below).
  - If the command refuses, the item says ``the record `<record>` is stale, because the base changed `<path>` after the acceptance (<commits>): delete it, commit, and start <who> with the prompt `<line>` again``. At its end it adds ``; no base follow-up: <cause>``. The cause is the first part of the message of the refusal, up to its first semicolon.
  - With no commit that holds the tree of the record, the cause of the staleness is `no commit of the branch holds the tree of the record (for example after a rebase; merge the base, do not rebase)`. When the base holds the record already, it is `no commit of the branch holds the tree of the record (the base holds the record already: it merged with the work, and a base follow-up needs the record on the branch)`: a merge of the base cannot fix this case.
  - The item can ask for a full run while SD929 names a listed file that the base and the branch both changed. Then the item adds ``; the base and the branch both changed `<path>`, so a full acceptance is due`` after the cause.
  - The item never offers a note follow-up for a cause of the base. An uncommitted edit that `accept` refuses does not replace the cause. It is 1 more clause at the end: ``; first commit <paths>: `accept` refuses an uncommitted edit``.
- When `HEAD` has the record, and the working tree or the index deleted it, the item says ``the record `<record>` is deleted: commit the deletion, then start <who> with the prompt `<line>` ``.
- A record can have an edit that `HEAD` does not have. A rule can refuse the commit of such a record, so `next` names the problem first:
  - With an item of `Invariants` or `Deviations` that is not valid (the codes above), the item starts with ``the plan of the change `<slug>` has an item that is not valid (<code> at <path>:<line>: <message>)``. The word is `spec` for an item of the spec. The rest of the text depends on `HEAD`:
    - For a record that `HEAD` does not have, staged or not, it says ``; delete the uncommitted record `<record>`, and take it out of the index with `git rm --cached --force --ignore-unmatch -- '<record>'`; the builder fixes the item and commits, and then starts the acceptor``. A commit that a rule refused leaves the record in the index, and the next commit would take that copy.
    - For a record that `HEAD` has, it says ``; restore the committed record with `git restore --staged --worktree -- '<record>'`; the builder fixes the item and commits; then run `spec-dna next <slug>` again``. The command drops only the edit. The committed record can hold the acknowledgement of a person, so this item does not ask to delete it.
  - With SD928 on and a record that breaks a rule of a valid record, it says ``the record `<record>` has an edit that `HEAD` does not have, and it is not valid (SD928: <first problem>); fix the record, then commit it alone``.
  - In each other case, it says ``the record `<record>` has an edit that `HEAD` does not have: commit the record alone, then run `spec-dna finish <slug>` ``.
- The record item is done (`[x]`) when the record is valid, fresh and `accepted`. It is open again when the code changed after the acceptance, when the record says `rejected`, and when the record is not valid.
- With a check of the record off, the done item says only that the checks that are on passed. A change that needs no record has the lines of 0.7.1, byte for byte. It also has the note of an old plan when its plan is old. The exception is the item `review` of merged work (below).
- The branch can have 2 rejected records since the last approval of the plan. Then the record item is an item of a person until the record of the head is valid, fresh and `accepted`. Its text is ``wait for the owner: 2 acceptance records of <slug> say `rejected` (<commit>, <commit>); a third run needs the word of the owner``.
  - `next` prints `[person]` for it, and `--json` adds `"person": true`.
  - With `approval = "branch"`, the line adds ``: commit `status: draft` of plan.md on its own, skipping the commit hook for that commit only and naming the skip in the body of the commit (the draft commit gives SD401 and SD910 reason 9), then the approver runs `spec-dna approve <slug> plan` ``.
  - The agent starts no third run ([the stop rule](diagnostics.md#the-stop-rule)). The last line of the checklist stays the line of `finish`.
- While the record item is open, `finish` stops, so the line of `finish` is not the next step. Then 3 outputs give the text of the record item. These are the line `next:` of [status](#status), the field `next` of `status --json` and the field `next` of `next --json`. The line `next:` ends with `[person]` when the record item is an item of a person. The checklist of `next` and its field `items` stay as they are. With a record item that is done, or with no record item, the 3 outputs give the text of the last item.
- A task of `Order` can name `spec-dna accept <slug>` with the slug of its change. Such a task closes with `finish` where the need rule turns the acceptance on, in the same way as a task that names `spec-dna finish <slug>`. The rule turns it on when SD927 is on in the head or in the tree of the lifecycle base. Thus a branch cannot change the gate with its own `spec-dna.toml`.
  - `next` counts the task "for `finish`", so the stage does not stay at `build`.
  - Step 0 of `finish` and `finish --dry-run` do not stop on it. Step 5.2 stops until the record passes.
  - In the profile `lite` the acceptance is off, so such a task stays an open task, as in 0.7.1.
  - The skill `write-plan` says: "Write no task for the review or the acceptance: `next` names them."
- An intent with no `class` stays in the stage `plan`, because the class decides the next artifact. If its status is `draft`, the last line asks for the class first and then for the status. If its status is `accepted`, the last line asks for the class, and says that `check` reads the change as `routine` until then. `check` does not change: it reads a change with no class as `routine`.
- A line that asks to approve a spec or a plan appears only when the file exists. With no file, the last line asks to write it with `spec-dna new`.
- With `[change] approval = "branch"`, each line that asks for an approval also says that an approver commits the `status` line alone. A commit that changes more than the `status` line is no approval commit.
- If the plan lists no path because the items of `Files` are not paths, the last line says so and shows the first such item. A path is a code span, or a plain path ([Files and paths](types.md#files-and-paths)).
- A routine change with an approved plan that lists no files has no step for the diff. The plan states this with one `Files` item that starts with `none` ([Files and paths](types.md#files-and-paths)). The line `[x] the plan lists no files: the change edits no file` replaces the step of the files. The stage passes `build` when each task of `Order` is closed, or when `Order` has no task, with or without a base. A higher-risk change keeps the step of the files. A paragraph under `Files` states the same when its first word is `none`, followed by `:`, `.` or the end of the paragraph (`None.`, `None: research only.`).
- The `Files` section of the plan can have a paragraph and no list item. If that paragraph is not in the `none` form, the plan lists no path. The line is "the section `Files` has a paragraph and no list item; write the paths as a list, or write `- none`" ([A paragraph under `Files`](types.md#a-paragraph-under-files)). With an `approved` plan, it is the last line. With a `draft` plan, it comes first among the lines of the plan, and the line of the approval stays the last. `status` shows it in the same way.
- A file of `Files` differs from the base if the diff against the base has a path that a `Files` item matches. The diff is the diff of the working tree. A file of the folder of the change does not count. With no base, the diff is unknown. Then a change with an approved plan stays in `build`.
- A file that differs only in the version of a marker does not count (rule M). This is the edit that `spec-dna upgrade` makes to a generated file. A modified file follows rule M when all these conditions are true:
  - both texts are UTF-8;
  - they have the same number of lines;
  - each pair of lines is equal, or differs only in the version of a marker of `<!-- spec-dna v<version> h:<hash> -->` or `<!-- spec-dna harness v<version> h:<hash> -->`.

  The version is digits and dots, and the hash is hexadecimal digits. A carriage return at the end of a line is not part of the marker. These files count:

  - an added file;
  - a deleted file;
  - a file with another edit;
  - a file with a changed mode;
  - a file with any other marker edit.

  The pin line of `spec-dna.toml` counts too. A marker on a last line that has no line feed also counts, because `upgrade` adds the line feed and the number of lines changes.
- The work can be in the base already, because an earlier pull request merged it. Then the step of the files is done, and the stage `build` ends, when 5 facts are true:
  - The plan is `approved`.
  - Each task of `Order` is closed.
  - The base is known.
  - No file of `Files` differs from the base.
  - A commit of the first-parent line of the base holds the work. The tree of the base has `plan.md`.
  - The commit is the newest commit of that line that adds `plan.md`, or a later one ([the record of merged work](diagnostics.md#the-record-of-merged-work)). A commit that is not in the base does not count. Its diff against its first parent changes a file of `Files` outside the folder of the change, as the stage reads `Files`. The same diff changes a file of the folder of the change. A squash commit or a merge commit can be such a commit.
  - The line of the step is ``[x] the files of `Files` are in the base already (since <12 characters>) [skill: execute]``. The commit is the newest commit that holds the work.
  - The next stages are the stages above, so the stage `deploy` ends with the line of `finish`. `status` shows the same stage.
  - The item of the proof is done for such a change. It says ``optional: the commands of `Proof` of <plan>: the code merged earlier (since <12 characters>), and a command can be old or can act on a shared environment; read each command before you run it``.
  - While the record item names a base follow-up, the item of the proof names the tie ([accept](#accept)). With a tie for each path of the fix, it says ``optional for you: the base follow-up runs `<command>` (task <id>: `<path>`), the checks that the base commits can affect; the other commands of `Proof` of <plan> are optional: the code merged earlier (since <12 characters>)``. With 2 or more commands, a comma separates them, and `and` comes before the last. With no tie for a path, it keeps the text above, and at its end it adds ``; no task ties `<path>` to a command``. `<path>` is the first path with no tie. The item stays done in both cases.
  - The item `review` is done too, for a change that needs no record. It says ``optional: review the commit <12 characters> that merged the work against <plan> (`git show <12 characters>`); the diff of the branch holds no work``. The commit is the commit of the line of the step. A change that needs a record keeps the record item. A change whose work is in the branch keeps the item `review the diff against <plan>`.
  - With no such commit, the lines of 0.8.2 stay. A merge by rebase gives no such commit, because it puts the code and the folder in 2 commits. A shallow clone gives none. Then `next` does not name `finish` for a change whose code merged earlier.
- A change that has a delta uses its `ADD` and `CHANGE` lines as the requirements to prove. A `REMOVE` line needs no evidence. A change with no delta line uses the requirements whose hash differs from the base. If the diff has a changed file of another change, only the documents that `Files` lists count. This is the rule of step 5 of `finish`.
- A requirement has evidence in the cases of [evidence](config.md#evidence). A `covers:` tag can name a requirement of an `ADD` line before `finish` writes it.
- A partial tag (`covers: partial <doc-id>#<key>`) is not evidence ([A partial tag](config.md#a-partial-tag)). Suppose a partial tag names a requirement that has no full evidence. Then the summary line of `next` says "no full evidence" in place of "no evidence". It ends with "; N of them have a partial covers: tag only" (N is a number).

  The item of that requirement names its id. It says "has a partial covers: tag only", the place of the tag, and "add a test that covers all of it". With no partial tag, the lines are the lines of 0.6.
- The change that the default branch finished is no longer in the tree, so it has no stage. `spec-dna log` lists it.
- The stage Maintain is not the stage of a change. `status` lists an open follow-up of an incident ([status](#status)).

In the `build` stage, `next` also names the next open task of the plan, also if the plan is a draft. It gives the id, the text, the files and the verification of the task. The task list is the `Order` section of `plan.md` ([Tasks of a plan](types.md#tasks-of-a-plan)).

`next` counts the tasks that are done and the tasks that are skipped. A skipped task has a reason in `Skip:`: it is not needed and is closed. With a skipped task, the line of the tasks ends with `, <n> not needed`. A task whose text names `spec-dna finish <slug>` with the slug of the change closes with `finish`. Such a task is not open, and the line of the tasks gets ``, <n> for `finish` `` after the part `not needed`.

A task of a person is an open task that an agent does not tick ([Tasks of a plan](types.md#tasks-of-a-plan)). Its line ends with `[person]` in place of the skill. Assume that each open task is a task of a person, and that no step of an agent is open. An example of such a step is a file of `Files` to change. Then the last line of `next` is `wait for a person: task <id> is a task of a person; an agent does not tick it`, and the stage stays `build`. If a step of an agent is open, it stays the last line.

A draft plan keeps the approval as its last line. When each task that does not close with `finish` is closed, the stage leaves `build`, and its last line names `spec-dna finish <slug>`. The first open task of an agent is the next task. A task of a person is the next task only if each open task is a task of a person.

### Skills

Each line of `next` has the name of the skill for its step. The list is fixed and has 9 names, in this order: `brainstorm`, `specify`, `clarify`, `write-plan`, `execute`, `tdd`, `review`, `verify` and `finish`.

With `--json`, each item has the field `skill`. An item of a person has the field `"person":true` too, and its text line ends with `[person]` in place of the skill. Such items are an open task of a person, and the line that waits for it. The skill of such an item stays `execute`, but an agent does not do the item.

| Step | Skill |
| --- | --- |
| The stage `plan` | `brainstorm` |
| The stage `design`, a spec to write or to approve | `specify` |
| An open concern (SD919) or an open question (SD922) | `clarify` |
| The stage `build`, a plan to write or to approve | `write-plan` |
| The stage `build`, an open task or a change of the code | `execute` |
| The stage `test`, a requirement with no evidence | `tdd` |
| The stage `deploy`, run the proof of the plan | `verify` |
| The stage `deploy`, review the diff, or the acceptance record of a change that needs one | `review` |
| The stage `closed`, or a change that is ready for `finish` | `finish` |

A line that is done has the skill of its own step. `spec-dna skill show <name>` prints the text of a skill, also for an agent with no skill folder. `next` never names `debug` and `post-mortem`: a failure and an incident are events, not stages of a change.

### Base and output

The base is the merge base of `--base` (default: `origin/HEAD`, then `[change] base`) and `HEAD`. `next` prints it. If git cannot name a base, `next` prints a note. The note is `note: no base for the change checks; pass --base <rev>, or run git remote set-head origin <branch>, or set [change] base`. The stage then stops at `build`, because the diff against the base is unknown.

With `[change] policy = "none"`, `next` says that the change process is off and reads no git data. It exits with 0.

With `--json`, the output is one object:

```json
{"slug":"dose-limit","class":"routine","stage":"build","base":"3f2a9c1b7e0d4a11...","items":[{"done":true,"text":"the intent is accepted","skill":"brainstorm"}],"next_task":{"id":"t2","text":"Close the valve","files":["src/valve.py"],"verify":"`pytest`"},"next":"change a file that `Files` of ...","proposal":null,"notes":[]}
```

A plan that a commit added when `spec-dna.toml` pinned a version before 0.8.0 needs no acceptance record. Assume that such a change would need a record if its plan were new, and that its folder has no `acceptance.toml`. Then `next` prints one note after the checklist. The note has the same text as `finish`:

```text
note: `docs/intent/dose-limit/plan.md` was added when spec-dna.toml pinned 0.7.1, before 0.8.0, so the change needs no acceptance record; to opt in, start one agent `acceptor` with the prompt `cd '/repo' && spec-dna accept dose-limit --brief`: its record ends the exemption
```

The root is the absolute root of the repository, in single quotes as in the record item. Where the harness writes no agent `acceptor`, the text says `one agent that did not build the change`. The note repeats in each `next` until `finish`. To opt in, start the acceptor with the prompt: its record in the folder ends the exemption, and `next` then shows the record item. With `--json`, the note is an entry of `notes`, before the note of the roll-up. A change in `lite`, and a change that would need no record, have no note.

The test merge with the local tip of the base can make the record of the change stale. Then `next` prints 1 note after the checklist ([the record of merged work](diagnostics.md#the-record-of-merged-work)). With `--json`, it is an entry of `notes`, before the notes below. `next` fetches nothing, and `status` prints no such note.

When the delta makes a roll-up document due ([finish](#finish)), `next` prints one note after the checklist. The note reads ``note: the delta makes summaries/valves due at finish; edit the text of a summary whose meaning changes, and name each other one in `spec-dna finish <slug> --holds <id>` ``. It names each due document, and `<slug>` is the slug of the change. It has no done state, asks for no edit and changes no stage. With `--json`, it is the last entry of `notes`. A closed change, a change with no delta and a project with no roll-up document have no note.

`Proof` of the plan can name test files that no item of `Files` matches. In the stages `plan` and `build`, `next` also prints one note for these files. It reads each code span of `Proof` that meets all these conditions:

- it has no white space and no `#`;
- it names a test file by its name (`test_*.py`, `*_test.go`, `*.test.ts`, `*Test.java`, or a source file in a folder `tests`);
- it matches `[evidence] tests`.

A leading `./`, a suffix `::<test>` and a suffix `:<line>` do not count. A folder and a data file, such as `tests/fixtures/data.json`, give no note. A test file gives the note only when the work adds or edits it. This is so when the file is not in the tree of `HEAD`, or when the diff against the base has it. A test file that exists and that the branch does not change gives no note, because SD913 does not report it.

The note reads ``note: `Proof` names `tests/test_valves.py` (and 1 more), and no item of `Files` matches it; add it to `Files`, or SD913 reports the edit of the test``. It names the first path and counts the others. A `covers:` id has a `#`, so it gives no note. With `[evidence] tests = []`, there is no note. With `--json`, it is an entry of `notes`.

Where SD917 is on, `next` prints one note for a change whose class is below its proposal ([classify](#classify)). SD917 is not on in `lite`, and it is not on when a rule turns it off. The note is the third line, after the first 2 lines:

```text
note: class `routine` is below the proposal `higher-risk` (moment code): `ci/test.yml` matches `ci/**` of `watch-paths`; raise the class, or name an accepted decision in `implements:`
```

The note names the class, the proposal, the moment and the first reason. The note ends with the advice to raise the class. Where each row that applies is `watch` or `size`, it also advises to name an accepted decision in `implements:`. The note has at most 300 bytes: a longer reason ends with `...`.

The note is no item. It does not change the next task and it never blocks a stage. A change at or above its proposal has no note. A change whose field `implements:` counts, and lifts each row that applies, has no note too ([The field `implements`](types.md#fields-of-an-intent)).

With `--json`, the field `proposal` comes before `notes`. It is `null` when the class is at or above the proposal, or when no row applies. Else it is the object `{"class","proposal","moment","reasons","implements"}`.

`reasons` holds the texts of at most 3 rows, in the order of the table. `implements` is the id of a field that counts, else `null`. The note is not in `notes`. Where SD917 is off, `next` has no field `proposal`.

`base` is a SHA, or `null`. `class` is `null` if the intent has no valid class, and with the policy `none`. `next_task` is `null` outside the `build` stage, and it is `null` if the plan has no open task. A draft plan can have one.

`next` is the text of the last item, or of the open record item in the stage `deploy` (above). An item of a person has `"person":true`; the other items have no such field. `notes` lists the notes, for example the note for no base.

The exit codes are:

- 0: done.
- 2: usage.
- 3: configuration, a different version pin, or a `--base` that is not a commit.
- 4: git.
- 5: no folder for the slug.

## skill

```text
spec-dna skill list [--json]
spec-dna skill show <name> [--json]
```

`skill` prints the skills of the workflow pack ([harness.md](harness.md#the-workflow-pack-and-reviewmd)). It reads no document, writes nothing and starts no program. The text of each skill is a constant of the binary, so the pin fixes it. It depends on the profile only.

`skill list` prints one line for each of the 11 skills, in the order of the table of the pack. A line has 5 columns:

- the name;
- the kind (`stage` or `event`);
- the stage (`-` for an event skill);
- the state in the project;
- the default.

```text
brainstorm  stage plan   on  on
clarify     stage design on  on
execute     stage build  off off
debug       event -      off off
```

- The state comes from `[harness] skills` of `spec-dna.toml`: `on` if the list has the name, else `off`. A project with a `spec-dna.toml` and no `[harness]` table has each skill `off`. With no `spec-dna.toml`, the state is `-`.
- The default follows the rule of [ADR 0023](adr/0023-default-skills-from-the-release-table.md). The rule reads the 7 skills of the design (D2) and the verdict of the skill in the table of the release. It also reads a constant of the release. With the constant `true`, the default is `on` only for a skill with the verdict `on`. With `false`, it is also `on` for a skill of the 7 whose verdict is not `off`. `init`, `upgrade` and SD507 use the same default.
- A configuration error gives exit code 3. A pin of another version gives the warning of [The binary of the pin](#the-binary-of-the-pin) on stderr.

`skill show <name>` prints the body of one skill, with no front matter and no marker. It is the text that `init` writes into `.claude/skills/spec-dna-<name>/SKILL.md`. In a project of the profile `lite`, it is the text of 0.7.1 ([harness.md](harness.md#the-workflow-pack-and-reviewmd)). It works for a skill that is off, and with no `spec-dna.toml`. Thus an agent with no skill folder can read the text of the step that `next` names.

The 11 names are the only names. These names give exit code 2:

- the adapter skill `spec-dna`;
- a folder name such as `spec-dna-review`;
- the name `accept` of the first build of 0.8.0 (it is part of `review`);
- the names `intent`, `spec` and `plan` of 0.6.

With `--json`, `list` prints one object, and `show` prints one object with the body:

```json
{"skills":[{"name":"brainstorm","kind":"stage","stage":"plan","state":"on","default":"on"}]}
{"name":"write-plan","kind":"stage","stage":"build","body":"When to use: ..."}
```

`stage` is `null` for an event skill. `state` is `null` with no `spec-dna.toml`.

Exit codes: 0 done; 2 usage or an unknown name; 3 configuration.

## finish

```text
spec-dna finish <slug> [--holds <id>]... [--dry-run] [--base <rev>] [--json]
```

`finish` ends a change ([Finish](dev/0.6.0.md#finish)). It applies the delta of the spec of `<intent folder>/<slug>/` to the requirements, checks the evidence, and deletes the folder. The author runs it in the pull request of the code. The review then sees the code and the new current truth in one diff. It stops at the first step that fails. A stop writes nothing.

1. Step 0: no task of `Order` in `plan.md` is open, and no document outside the folder links into it. An open task is a task that is not `[x]` and has no reason in `Skip:`. A change with the intent status `closed` is abandoned, so its tasks do not count. A task that is open in the approved plan and that `plan.md` does not have, by its id, is open too: the stop marks it `(not in the plan of the branch)`. The approved plan is the plan of the lifecycle base. With `[change] approval = "branch"`, it is the text that an approval commit of the branch approves.

    An open task stops `finish`, and the stop lists the open tasks. It gives the first 10 with their text, then the ids of the others. An open task whose text names `spec-dna finish <slug>` with the slug of the change is not open: `finish` closes it, and its `Hours:` counts. If another open task holds `spec-dna finish` with no slug or with another slug, the reason ends with ``; a task closes with `finish` only when its text names `spec-dna finish <slug>` `` (with the real slug). A duplicate id of a task is not counted, as for `next` ([types.md](types.md#tasks-of-a-plan)).

    The link check reads a Markdown link or image, `[[id]]`, `depends-on`, `supersedes` and `from`. It skips a stub, a generated index and the locked text of an accepted decision. It lists each reference and stops, also in the profile `lite`. `check` runs the same search for each change folder and reports a reference as SD612 ([diagnostics.md](diagnostics.md#links-drift-and-quality-sd601-to-sd612)). Thus the author sees the stop before `finish` runs.
2. Step 1: the intent is `accepted` and the plan is `approved`. The spec is `approved` for a `higher-risk` change and for a spec that has a delta line. An intent with the status `closed` runs steps 0 and 1, and then `finish` deletes the folder. It applies no delta.
3. Step 2: no open concern (SD919), no open question (SD922), and each decision of `Decisions` is `accepted` (SD920).
4. Step 3: each delta line is valid against the tree (SD914). A `CHANGE` or `REMOVE` hash is the hash of the requirement now. The delta is the delta of the base tree: an approved delta must not change. If the delta is the same as in the base tree, or the base tree has no such change (the branch adds it), `finish` also compares it with the delta at the newest approval commit of the spec in `base..HEAD` (the newest commit there that sets the status `approved` on `spec.md`, if its change to `spec.md` is the `status` line and nothing else; the destination and the title of a link are no text). If the text of a delta line differs from either, `finish` stops with SD914, in every profile. A nested line or a paragraph break of a delta line is not compared here: SD943 reports it. For the base tree, the message says: correct the delta in a pull request of its own, set the spec to `draft` and approve it again there, merge it, and run `finish` again (with `approval = "base"`, the new approval comes in a later pull request). For the approval commit: set the spec to `draft`, approve it again, and run `finish` again. `finish` reads no commit of the base, so after a squash merge it compares with the base tree only ([SD943](diagnostics.md#an-approved-artifact-that-changed-sd943) reports the edit in the pull request that holds it). The pull request changes each interface document of `Interfaces`, or a file that it cites.
5. Step 4: it applies the delta in memory.
    - `ADD` writes a list item after the outermost requirement item that holds the last requirement item. So a nested last requirement gives a sibling of the top-level items. The item has the indent and the marker of that item (an ordered list gets the next number, counted after the removals).
    - With no item, `ADD` writes into the section `Requirements` (`Rules` for a rule), and it adds the section if needed.
    - `finish` writes a document that does not exist at `<root>/<id>.md`. The document has the status `active`, the H1 from the id, a `Requirements` section (`Rules` for a rule) and the items. It has the line `type: requirements` only where the place gives no type.
    - `CHANGE` replaces the sentence on one line. It keeps the key, the nested lists and the `aliases` and `verified-by` markers (also a marker inside a sentence that wraps).
    - `REMOVE` deletes the lines of the item. If the item holds a nested requirement, the delta must have a `REMOVE` line for each nested key too. Else `finish` stops at step 4 and names the key.
    - `finish` stops at step 4 if the result would drop a requirement that no `REMOVE` line names.
    - A document id that ends in `.md` gives SD914: write the id without `.md`.
    - A relative link of a delta line moves to the path of the target document.
    - The result keeps CRLF, a BOM and the final newline of each file.
    - A line that the tree applies already is skipped, so a second run changes nothing.
6. Step 5: each requirement that the delta adds or changes has evidence (SD916). A partial `covers:` tag alone is not evidence. For a change with no delta, each requirement whose hash differs from the base has it. The result may add no error. The only exceptions are these:
    - SD305 for a new document;
    - SD641 and SD642 for a roll-up document that `finish` leaves stale (see the roll-up, below).

    With `[evidence] reports`, step 5 has 2 more parts, and the numbers of the steps stay. Step 5.1 runs first: each test report must be present, readable and fresh (SD613 to SD615). A plain stamp that says that the report is older than the code tree (SD622) gives a note with the word warning. It stops step 5.1 only where a rule makes SD622 an error.

    Step 5.4 is the check of the evidence. A requirement that has a tag also needs a bound test case that passed in the reports (SD617). With `[evidence] reliable-for`, a requirement of a covered change can pass fewer times than `[evidence] reliable-runs`. Such a requirement stops step 5.4 with SD620 ([Proof levels and the proof debt](config.md#proof-levels-and-the-proof-debt)).

    A test file with a tag that no report names (SD626) and a tag above a group (SD623) give a note with the word warning. They stop step 5 only where a rule makes them an error.

    With the reports, `finish` also prints one note for each requirement whose `[[proof]]` entry in the record differs from the cases that the tree binds now (SD944). It stops nothing, and it prints none where SD944 is off for the project and for each root.

    A proof debt (`proof-owed`) is no evidence for SD916, SD617 and SD620. Run the tests and `spec-dna evidence stamp` before `finish`, in the same checkout ([Test reports](test-report.md)). The steps are off in `lite`.
7. Steps 5.2 and 5.5: the acceptance record ([accept](#accept)). They run in `standard` and `strict`, and in `lite` only with a rule that turns the group `acceptance` on. A change needs a record when both of these conditions are true ([diagnostics.md](diagnostics.md#the-acceptance-record-sd927-to-sd935)):
    - `[change] acceptance-for` asks for it, or a role of [`[owners]`](config.md#the-table-owners) matches a role path of the change;
    - its plan is new: the branch added it, or the commit that added it on the base pinned 0.8.0 or later.

    A closed change and a change with no plan need none. For a plan of an older pin, `finish` prints on stderr ``note: `<plan>` was added when spec-dna.toml pinned <pin>, before 0.8.0, so the change needs no acceptance record; to opt in, start one agent `acceptor` with the prompt `cd '<root>' && spec-dna accept <slug> --brief`: its record ends the exemption``, and it runs no step 5.2. When the folder of the change has `acceptance.toml`, the change opted in. It needs its record as a change of 0.8.0 does. Step 5.2 checks the record (SD927 to SD933 and SD941), and `finish` prints no note.

    Step 5.2 comes after step 5.1 and before the evidence (step 5.4). It reads `<folder>/acceptance.toml` of `HEAD`. It stops at the first code that is not off, in this order:

    - SD927: no record.
    - SD928: the record is not valid, or the `brief` of an entry is not the brief of its adding commit.
    - SD929: the code or the documents that the record lists changed. For merged work, a base commit that only adds lines and brings back no removed line is no change ([the record of merged work](diagnostics.md#the-record-of-merged-work)). While the folder exists, the fix for a cause of the base starts with ``run `spec-dna next <slug>`: it names a base follow-up when the record allows one; else``, and then gives the full run.
    - SD930: the result is `rejected`.
    - SD931: 2 acceptors have one session and one agent.
    - SD932: with `approval = "branch"`, a commit of the record also changes another path, or an entry of `acknowledged-by` does not count. A commit that only adds or fills a base follow-up keeps the counted entries ([the acknowledgement](diagnostics.md#the-acknowledgement-with-branch)).
    - SD933: the record has too few acceptors, or no entry for a role of `[owners]` that matches.
    - SD941: with `approval = "branch"`, the record comes after 2 rejected records, and no approval of the plan comes after the second.
    - SD936: an item of `Invariants` is not valid.
    - SD937: the hash of an item of `Invariants` is stale.
    - SD938: an invariant has no answer, or a deviation has no entry or another text in the record.
    - SD939: an item of `Deviations` is not valid.
    - SD940: a `spec` deviation names no line of the delta and no change folder.
    - SD934: with `approval = "branch"`, a deviation has no acknowledgement of an approver (part 5.3 of step 5: a stop prints `step 5`).

    When `finish` reads the record, it can print 1 note on stderr about the local tip of the base. It can print the note also with `--dry-run` and before a stop. The reason for the note is that the test merge with that tip makes the record stale ([the record of merged work](diagnostics.md#the-record-of-merged-work)). It fetches nothing. The note changes no exit code and no field of `--json`.

    The branch can have 2 or more acceptance records (`n`). Then, after step 5.2, `finish` prints the line `Acceptance runs: <n>, <r> rejected`, where `r` of the records say `rejected`. It does so in each mode and also with `--dry-run`. It is the count of D74: a record is one life of `acceptance.toml` in the commits of the branch ([the stop rule](diagnostics.md#the-stop-rule)).

    The line comes with a second line that tells the author to add it to the commit message of the change. The merge of the pull request acknowledges the runs, as it acknowledges a deviation. With `--json`, the object has the key `acceptance_runs` with `{"runs", "rejected"}` in the same case.

    Step 5.3 comes after step 5.2. For a change that needs a record, `finish` prints the deviations of the record after the line `Hours:` (also with `--dry-run`). It prints these lines:

    - the line `Deviations: <n>`;
    - one line `- <id> (<kind>), <verdict>: <text>` for each deviation;
    - a last line that says who acknowledges them. With `approval = "base"`, this is the merge of the pull request. With `approval = "branch"`, it is the entry of an approver in `acknowledged-by`.

    It lists each `[[deviation]]` entry of the record in the order of the record, with its verdict. Thus the acknowledgement covers the list that the record holds. SD938 already stops at a plan item that the record does not answer. With `approval = "branch"`, SD934 asks for the acknowledgement of an approver, and `approve <slug> acceptance` gives it ([approve](#approve)).

    If the record does not read (SD928 is off), the list holds the items of the plan with no answer. The text output then says that the record did not read and shows no verdict. In `--json`, each object has the verdict `none` and the extra key `"record":"unread"`. The text of an entry shows on one line. A change with no deviation prints nothing.

    With `approval = "branch"`, a base follow-up can carry the acknowledgement of an approver. Then step 5.3 prints one more line for each such follow-up, after the line of the approver: ``follow-up <n> (base) carried the acknowledgement of <e-mail>, <e-mail>``. `<n>` is the number of the follow-up in the record. The list holds the entries that still count, as the walk of the commits finds them. The approver acknowledged the text of the record before the first base follow-up, and read no base diff.

    A change with no deviation prints no line. With `approval = "base"`, there is no such line. `--json` has no new field.

    Step 5.5 comes last. It moves each record that the folder has, also in `lite` and for a routine change in `standard`, where no rule needs it. With no record and no need, it writes nothing. It moves the record to `.spec-dna/accepted/<slug>.toml`, or to `<slug>-2.toml`, `<slug>-3.toml` and so on if the file exists. The archive file is one of the files that `finish` writes, so `--dry-run` lists it, and `finish` stages it.

    If git ignores the path, step 5 stops before it writes, and the message names the rule (`git check-ignore -v`). The numbers of the steps and the value 6 of `--json` on success stay as they are.

The roll-up ([design](dev/0.8.0.md#d54-finish-next-and-mv-with-summaries)) runs after the evidence, and before step 5.5 and the check of the result. It has no step number, because it never stops. A roll-up document ([refresh](#refresh)) is due when its frontier holds a requirement of a document that a line of the delta names. This holds for the verbs `CHANGE`, `REMOVE` and `ADD`. For each due document that is stale in the result, `finish` does one of these:

- If the change edited the text of the document, `finish` writes its pins. The change edited the text when it differs from the text in the tree before the commit that added the plan. With no such commit, the compare uses the base. Thus an edit that merged in an earlier pull request counts, and `check` gives no SD645 for it.
- Else, if `--holds <id>` names the document, `finish` writes its pins. This is the claim that the text still holds, and `check` gives SD645 for it.
- Else `finish` leaves the file as it is and prints the document as stale. Step 5 does not count SD641 and SD642 of that document, and `finish` exits with code 0. `check` then gives SD641 (an error in `standard` and `strict`) until the author edits the summary and runs `refresh`, or runs `refresh --holds`.

`--holds` takes one id, and it can come more than once, for example `--holds summaries/valves --holds system`. Each id holds its own document only. An id that names no due roll-up document gives exit code 2, and `finish` changes nothing. A closed change and a project with no roll-up document have no due document, so `--holds` gives exit code 2 there too. A file with a byte order mark and a path with a symbolic link stay stale, because `finish` writes no pin there.

The roll-up also runs with `--dry-run`, and it writes nothing then. It prints these lines before the line `Hours:`:

- ``roll-up: re-pinned <id> (the change edited its text)``
- ``roll-up: held <id> (--holds)``
- ``roll-up: stale <id> (<reason>); edit it and run spec-dna refresh <id>, or run spec-dna refresh <id> --holds``

With `--dry-run`, the first 2 lines say `would re-pin` and `would hold`. The `<reason>` lists each stale pin as `<pin> changed`, and each item with no pin as `<item> has no pin`. A project with no roll-up document has none of these lines.

If no step stops, `finish` first searches for the lines that name the folder in other files. Step 0 finds the links of documents, but not a comment in code. The search reads the tracked files, and the untracked files that git does not ignore. The check SD906 uses the same search ([diagnostics.md](diagnostics.md#checks-of-the-change-lifecycle)).

It looks for the path `<intent folder>/<slug>`, and then the end of the line or a character that is no letter, digit, `-` or `_`. Before the path, it needs the start of the line or a character that is no letter, digit, `-`, `_`, `.` or `/`. It skips the documents of the corpus, the folder itself and `.spec-dna/`. For one or more lines, `finish` and `finish --dry-run` print this warning on stderr before any write, also with `--json`:

```text
warning: 2 line(s) in files that are no documents name the folder `docs/intent/dose`, which `finish` deletes (`check` reports a line of a tracked file as SD906, where that code is on); edit each one:
  src/dose.py:3
  tests/test_dose.py:12
```

The warning stops nothing, and it changes no exit code and no JSON. A run that stops at a step prints no such warning. The search finds only the full path of the folder, not a relative link.

After the commit of `finish`, `check` reports each such line of a tracked file as SD906. SD906 is a warning in `standard` and `strict`, and off in `lite`. The list of `finish` can also hold an untracked file, which SD906 never reads. `check --json` lists each SD906 line. The plain output of `check` prints each line, but a code with more than 10 warnings is one line with a count.

Then `finish` writes all the files in one pass. Then it deletes the tracked files of the folder and stages each path with `git add -A`. It makes no commit. The author reads the diff and commits it in the pull request of the code or in a pull request of its own.

`finish` adds these labels of the tasks of the plan ([types.md](types.md#tasks-of-a-plan)):

- the label `Hours:` (the estimate) of each task that is not a duplicate and is not skipped;
- the label `Actual:` (the real hours) of each task that is not a duplicate. A skipped task counts too, because its time was spent.

It prints the line `Hours: <low>` or `Hours: <low>-<high>` (also with `--dry-run`), with no zero after the last digit (`3.5`, `4`). If a task has `Actual:`, the line is `Hours: <estimate>, actual <n>`, or `Hours: actual <n>` if no task has an estimate. A plan with no `Actual:` prints the line as before. A task with a number counts as the range of equal ends, so a plan with `Hours: 1-2` and `Hours: 1.5` gives `Hours: 2.5-3.5`.

The next line says to add this line to the commit message of the change, and to keep it in the squash message. The reason is that `finish` makes no commit. No task and no value of `Hours:` stops `finish`. It prints these notes:

- A task has a value that is no number and no range, for example `soon` or `3-1`. `finish` prints the note ``the task `<id>` has the value "<value>" in `Hours:`, which is no number of hours and no range; no total``, one for each such task. It prints no total of the estimates. The line `Hours: actual <n>` still prints if a task has `Actual:`.
- A task has no `Hours:`, and no value is invalid. `finish` prints the note ``the tasks `<id>`, `<id>` have no `Hours:`; the total leaves them out``. The total of the other tasks still prints. For one task, the note is ``the task `<id>` has no `Hours:`; the total leaves it out``.
- A task has an `Actual:` that is no number (a range is not a number), for example `soon` or `1-2`. `finish` prints the note ``the task `<id>` has the value "<value>" in `Actual:`, which is no number of hours; no actual total``, one for each such task. The line has no actual part.
- A done task has no `Actual:`, and another task has one. `finish` prints the note ``the done tasks `<id>`, `<id>` have no `Actual:`; the actual total leaves them out``. For one task, the note is ``the done task `<id>` has no `Actual:`; the actual total leaves it out``. A skipped task needs no `Actual:`.
- No task has `Hours:` or `Actual:`: no line and no note.

`log` and `stats --sdlc` read the line from the commit that deletes `intent.md`. Nothing checks the value: the line is a record. The section `Hours` of a plan is not read.

These rules apply to `Hours:`:

- The label `Hours:` of a task has a number or a range ([Tasks of a plan](types.md#tasks-of-a-plan)). The number can end with `h` (`1.5h`). The line `Hours:` of a commit message has no `h`: `Hours: 3.5h` is not read, and the value is absent. The same holds for the number after `actual`.
- A number of the line `Hours:` of a commit message has up to 7 digits before the `.` and up to 2 after it. A longer number is not read. A range of the line is `<a>-<b>` with `a` not above `b`, and spaces or tabs can be around the `-`.
- `log` reads the commit that deletes `intent.md`. For a merge-commit merge, that is the commit of the branch. Thus the line must be in that commit and not only in the message of the merge commit.

These rules apply to the files:

- `finish` writes a generated index again if it lists a deleted file, so `check` gives no SD610.
- `finish` needs the folder to be tracked and equal to `HEAD`. An untracked file in the folder, or an edit that is not committed, stops it.
- It also stops if it must write a file that has an edit that is not committed, because it stages each file that it writes.
- `finish` writes and deletes no path that has a symbolic link, also as the last part of the path, and no path outside the repository.
- It checks all the paths before it writes the first file, in `--dry-run` too.

The base is the merge base of `--base` (default: `origin/HEAD`, then `[change] base`) and `HEAD`. An `accepted` change needs it. A `closed` change needs none. The base of step 3 does not depend on `[change] policy`, and the stops do not follow the profile or a `[rules]` entry.

`--dry-run` writes nothing. It prints the diff of each file that `finish` would write, and `remove <path>` for each file that it would delete. With `--json`, the output is one object:

```json
{"slug":"dose-limit","ok":true,"dry_run":true,"step":6,"diagnostics":[],"files":[{"path":"docs/requirements/valves.md","action":"write","diff":"--- a/..."},{"path":"docs/intent/dose-limit/intent.md","action":"remove","diff":""}],"deviations":[{"id":"d1","kind":"plan","text":"The timeout check moved to `src/sensors.rs`.","verdict":"accepted"}],"hours":{"low":2.5,"high":3.5},"actual":4}
```

`deviations` is the list of the `[[deviation]]` entries of the record as `{"id","kind","text","verdict"}`, with the extra key `"record":"unread"` when the record did not read. The output has the key only in these 2 cases:

- the record has a deviation and the change needs a record;
- the pin of `spec-dna.toml` is 0.8.0 or later.

A project of 0.7.1 with no deviation sees the output of 0.7.1.

`hours` is the total of the `Hours:` labels of the tasks as `{"low","high"}` (equal for a number), or `null`. `actual` is the total of the `Actual:` labels as a number, or `null`. A stop has `"ok":false`, the `step` that failed, a `reason`, and the `diagnostics` of the stop. `files` is then empty, and the output has no `deviations`, no `hours` and no `actual`. [diagnostics.md](diagnostics.md#stops-of-finish) lists the stops.

`rollup` is `{"repinned":["<id>",...],"held":["<id>",...],"stale":[{"id":"<id>","pins":["<pin>",...]}]}`. The output has the key only if the tree has a roll-up document. A stop has no `rollup`.

In the profiles `standard` and `strict`, a success that writes also prints this note on stderr, in the text output only:

```text
note: list the lessons of this change for the person: the target file, the text and the evidence of each; edit no target file before the person accepts the lesson
```

A stop, `--dry-run`, `--json` and the profile `lite` print no such note. [harness.md](harness.md#lessons) says what a lesson is and how an accepted lesson enters the repository.

When a document of requirements got `ADD` lines and is still `draft` in the result, `finish` also prints one note on stderr, with `--dry-run` too ([SD625](diagnostics.md#a-tag-in-a-draft-document-sd625)). The note names each such document with its count of added requirements, in the order of the ids. A new document that `finish` creates has the status `active`, so it is not in the list. `finish` changes no status.

```text
note: each document in this list is `draft`, so `check` does not check the evidence of its requirements: `requirements/valves` (2 added). `finish` does not change a status. Set `status: active` in the front matter of the document when its requirements need evidence; SD608 then reports each requirement that has no test (SD625)
```

`lite` and a rule that turns SD625 off print no such note. `--json` prints no note, as it prints none of the other notes.

`finish` is the one command that deletes documents. It deletes only the files of the intent folder, and only after the steps. Git is the archive.

## status

```text
spec-dna status [--group <name>] [--base <rev>]
```

`status` lists each change of the working tree. For each change it gives these items:

- the class, the stage and the statuses of the intent, spec and plan;
- the areas and the next gate;
- the progress of the tasks:
  - `done/total`;
  - `skipped <n>` if a task is skipped;
  - `finish <n>` if a task closes with `finish`;
  - the id of the next open task, with `[person]` after it if it is a task of a person;
- the token `partial <n>` when `<n>` requirements of the change have a partial `covers:` tag and no full evidence. In `status --json`, this is the integer field `partial`, 0 if there is none.

The line `next:` of `status` gives the last item of [next](#next), or the open record item in the stage `deploy`. It ends with `[person]` when that item is an item of a person. A started change (an `accepted` intent) that has had no commit for `stale-days` days is `stale` (SD911). `status` also gives the number of started changes and the limit `max-started`.

Where SD917 is on (not in `lite`, and not off by a rule), the line of a change has the token `proposal <class>` after its class. The token shows when the class is below the proposal of the change ([classify](#classify)) and no field `implements:` counts for it. `status --json` has the field `proposal` for each change, with the form that [next](#next) gives, and `null` when the class is at or above the proposal. Where SD917 is off, `status` has no token and no field.

```text
dose-limit routine proposal higher-risk build intent accepted spec - plan approved tasks 1/3 next-task t2
```

`status` ends with the line `proof: 3 owed (manual 1, environment 2)` when both of these conditions are true:

- a requirement of an active document has a proof debt and no evidence;
- a code of the group `proof` is on (not in `lite`, unless a rule turns one on).

The line gives the count, then the count of each reason that has a debt ([Proof levels and the proof debt](config.md#proof-levels-and-the-proof-debt)). `status --json` has the object `proof` at its end, only when a requirement has a `proof-owed` marker. A project with no marker gets the JSON of 0.7.1. An example of the object is `{"owed":3,"by_reason":{"manual":1,"environment":2,"external":0,"pending":0}}`.

`status` reads no report, so it counts the debts only. With the policy `none`, `status` has no `proof`.

`status` ends with the line `drafts: <n> covered requirement(s) in draft documents`, and the lines of the documents below, when 3 facts are true:

- `<n>` is above 0. It counts the requirements of documents with the status `draft` that a full `covers:` tag names. A requirement with 2 or more full tags counts once, and a partial tag does not count.
- A code of the group `proof` or `reports` is on.
- The change policy is not `none`.

The line follows the line `proof:`. Since 0.10.4, one more line follows it for each such document, in the order of the documents. Its form is ``draft document <id>: <n> covered requirement(s); its evidence is not checked while it is `draft`; set `status: active` when they need evidence``. `status --json` then ends with the array `draft_documents` (an object `{"id","covered"}` for each document) and the number field `draft_covered`. Else the lines and the fields are absent, so `lite` prints none of them. `status` reads no report. It names the documents also when SD625 is off or the root is `lite`, because the line follows the codes of the group `proof` and `reports`. [check](#check) gives the same count as a note, and SD625 gives a warning for a draft document that holds a full tag, where SD625 is on.

Then `status` lists each open follow-up of an incident. A follow-up is an item `- [ ]` in the `Follow-ups` section. The list gives the incident id, the path, the line and the text, and it ends with `[skill: post-mortem]`. This is the stage Maintain. The follow-ups are not part of a group, because an incident has no areas.

```text
policy three-class, base 3f2a9c1b7e0d, 1 started (max 3)
dose-limit routine build intent accepted spec - plan approved tasks 1/3 next-task t2 areas valves
  next: change a file that `Files` of docs/intent/dose-limit/plan.md lists: none differs from the base
follow-up incidents/valve-stuck: docs/incidents/valve-stuck.md:13 Add an alarm for a stuck valve. [skill: post-mortem]
```

`--group <name>` lists only the changes that are in the group. A group is a name of `[groups]` and its areas ([Areas and groups](dev/0.6.0.md#areas-and-groups)). A change is in the group in one of these cases:

- An area of the group is in the `areas` of its intent.
- An area of the group is the area of a delta target.

The area of a delta target is the first folder under the folder of the layer of `requirements`. For example, the target `requirements/valves/closing` is in the area `valves`. The counts of started changes are the counts of the project. An unknown group is a usage error (exit code 2). [context](#context) has the option `--group` too.

The base and the policy `none` work as for [next](#next). The output has `notes` for the no-base note. With `--json`, the output is one object:

```json
{"version":"0.6.0","policy":"three-class","base":"3f2a9c1b7e0d4a11...","started":1,"max_started":3,"notes":[],"changes":[{"slug":"dose-limit","path":"docs/intent/dose-limit","title":"Dose limit","class":"routine","statuses":{"intent":"accepted","spec":null,"plan":"approved"},"approved_in":{"intent":"base","spec":null,"plan":"base"},"stage":"build","next":"change a file that ...","stale":false,"areas":["valves"],"tasks":{"done":1,"skipped":0,"finish":0,"total":3,"next_task":{"id":"t2","text":"Close the valve","files":["src/valve.py"],"verify":"`pytest`"}},"partial":0,"proposal":null}],"follow_ups":[{"incident":"incidents/valve-stuck","path":"docs/incidents/valve-stuck.md","line":13,"text":"Add an alarm for a stuck valve.","skill":"post-mortem"}]}
```

A status is `null` if the file is absent. `class` is `null` if the intent has no valid class, and the text shows the token `none`. `approved_in` gives the source of the approval of each artifact:

- `"base"` (the base tree has the same status);
- `"branch <short sha>"` (the approval commit that set the status, with `[change] approval = "branch"`);
- `null` (the status is not `accepted` or `approved`, the file is absent, or no approval counts).

The short sha has 12 characters. With `approval = "branch"`, the text adds `(base)` or `(branch <short sha>)` after each `accepted` or `approved` status. With `approval = "base"`, the text does not change.

Each item of `follow_ups` has `"skill":"post-mortem"`. `max_started` is `null` if the layer has no limit. `areas` lists the areas of the intent, then the areas of the delta targets. `tasks.done` counts the tasks with `- [x]` and no reason in `Skip:`. `tasks.skipped` counts the skipped tasks, and `tasks.finish` counts the open tasks that close with `finish` (a number). `tasks.next_task` is the next open task whatever the stage is, and it is `null` if the plan has none.

The exit codes are:

- 0: done.
- 2: usage, or an unknown group.
- 3: configuration, a different version pin, or a `--base` that is not a commit.
- 4: git.

## classify

```text
spec-dna classify [<slug>] [--base <rev>] [--head <rev>] [--json]
```

`classify` prints the proposal of the class of a change: `small-fix`, `routine` or `higher-risk`. It also prints the moment of the change and the reasons of the proposal. It reads files and git, and it uses no model and no network. It writes nothing: a person changes the `class` of the intent. It runs in each profile, also in `lite`, where SD917 is off.

With a slug, `classify` reads that change, also when the diff does not touch it. With no slug, it reads these items:

- each change of the diff that has an intent;
- each change of the branch that the diff does not hold (only with a key `watch-paths` or `large-change`);
- the paths of the diff that no change holds.

The base is the merge base of `--base` (default: `origin/HEAD`, then `[change] base`) and `HEAD`. With no base, a note says so, the rows read the head tree only, and `implements:` never counts. A change that the diff deletes gets the facts of its base tree. A finished change has no folder, so it has no proposal.

### The rows

The proposal is the highest floor of the rows that apply. This table lists the rows in their order:

| Row | Floor | The row applies when | Sets the class for the acceptance |
| --- | --- | --- | --- |
| `layer-delta` | `higher-risk` | A delta line targets a document of a layer of `[change] high-risk-layers` | yes |
| `layer-diff` | `higher-risk` | For a change with no delta line, the diff changes, adds or removes a requirement of such a layer | yes |
| `path` | `higher-risk` | A path of the diff, or an item of `Files`, matches a glob of `[change] high-risk-paths` | yes |
| `watch` | `higher-risk` | A path of the diff that belongs to the change matches a glob of `[change] watch-paths`. At the moment `plan`, an item of `Files` counts too | no |
| `size` | `higher-risk` | At the moment `code`, the diff of the change has more files or more lines than `[change] large-change` | no |
| `owner` | `routine` | A path of a diff with no change matches a glob of `[owners]` | no |

The first 3 rows are the facts that SD917 read in 0.8.2. Only these rows set the class for the acceptance ([the acceptance record](config.md#the-acceptance-record)). The rows `watch` and `size` raise the proposal only, and SD917 reads each of them only when its key is in the configuration. They apply only to a change of the branch ([The change of the branch](#the-change-of-the-branch)). [The table `change`](config.md#the-table-change) gives the keys, the size count and the files of the tool that these 2 rows skip. The row `owner` shows in `classify` only, because SD917 does not read it.

With no row, the proposal of a change with an intent is `routine`. For the paths that no change holds, it is `small-fix` with the policy `three-class`, and `routine` with the policy `two-class`.

### The change of the branch

The rows `watch` and `size` read only a change of the branch: the change that the branch works on. Another change gets neither row, also when its `Files` match a path of the diff. The same holds in SD917, `next` and `status`. The changes of the branch are, in this order:

1. Each change with a path of its folder in the diff, and each change that a commit of the branch added and deleted.
2. If there is none: each started change whose slug is a whole word in the subject of a commit of the branch. A started change has an intent with the status `accepted`. A whole word has no letter, digit, `-` or `_` just before it and just after it. Thus the subject `feat: build dose-limit` names `dose-limit`, and `dose-limits` and `dose-limit-2` do not.
3. If there is none: the only started change for which both of these are true:
    - its plan has an open task (`- [ ]`);
    - its `Files` match a path of the diff.
4. If there is none: no change.

Thus a diff with no change of the branch gives no row `watch` or `size`, also when 2 started changes match with open tasks. `classify` shows the rows in the block `diff`, and SD917 does not read them. A `classify <slug>` for a change that is not a change of the branch gives no row `watch` or `size`.

With one change of the branch, each path of the diff belongs to it. With more, a path belongs to each change of the branch whose folder or `Files` hold the path. The rows `layer-delta`, `layer-diff` and `path` keep the rule of 0.8.2. A path belongs to a change when the change is the only change of the diff, or when its `Files` match the path. With no slug, a change of the branch that the diff does not hold gets none of these 3 rows.

### The moment

The moment is `code` when a path of the diff outside the folder of the change and outside `.spec-dna/` belongs to the change. Else it is `plan` when the change has a plan. Else it is `none`.

With a key `watch-paths` or `large-change`, a path belongs to a change by the rule of [The change of the branch](#the-change-of-the-branch). Thus a change that is not a change of the branch has the moment `plan` or `none`. With neither key, a path belongs to a change by the rule of the rows `layer-delta`, `layer-diff` and `path`.

At the moment `code`, the row `watch` reads the paths of the diff only. At the moment `plan`, it reads the items of `Files`, so a person can raise the class before the approval of the plan.

Each row reads each fact that exists at the moment. For example, the row `layer-delta` reads the delta lines of a spec also at the moment `none`.

### Output

The text has one block for each change:

```text
change dose: class routine, proposal higher-risk (moment code)
  higher-risk: `ci/test.yml` matches `ci/**` of `watch-paths`
  question: does an approved higher-risk design hold the contract of this change?
```

- The class is `not set` for an intent with no valid `class`.
- The block has one line for each row that applies, with no limit. SD917, `next`, `status` and their JSON keep their own limit of reasons.
- The last line is the question when the class is below the proposal and no field `implements:` counts. It is ``implements: `<id>` holds the contract of this change`` when a field counts and each row that applies is `watch` or `size`. Else it is `the class is at or above the proposal`.
- A field `implements:` that does not count adds the line ``implements: `<id>` does not count: <cause>`` before the last line ([The field `implements`](types.md#fields-of-an-intent)).
- The block `diff: proposal <proposal> (moment code)` and its reasons come after the blocks of the changes. This block has no last line. It reads 2 sets of paths. Its rows `layer-delta`, `layer-diff` and `path` read the paths that no change of the diff holds. Its rows `watch` and `size` read the paths that no change of the branch holds.

  Its row `owner` applies only to a diff with no change. SD917 reads no row `watch` or `size` of this block.
- With no change and no path in the diff, the text is `no change and no path in the diff`.
- A note of the base comes first, as the line `note: <text>`. When a later merge base with `origin/HEAD` replaces an older `--base`, the note is the note of [check](#check), word for word. `next` and `status` print the same text.

With `--json`, the output is one object:

```json
{"version":"0.12.1","base":"3f2a9c1b7e0d4a11...","changes":[{"slug":"dose","class":"routine","proposal":"higher-risk","moment":"code","below":true,"implements":null,"rows":[{"row":"watch","floor":"higher-risk","text":"`ci/test.yml` matches `ci/**` of `watch-paths`","path":"ci/test.yml","glob":"ci/**"}]}],"diff":null,"notes":[]}
```

`base` is a commit, or `null`. `class` is a string, or `null` for an intent with no valid `class`. `below` is true when the class (`routine` when it is not set) is below the proposal. `implements` is the id of a field that counts, else `null`.

`rows` lists each row that applies, with no limit. Each item has `row`, `floor` and `text`, and the fields of its row:

- `id` and `layer` for `layer-delta`;
- `id`, `layer` and `path` for `layer-diff`;
- `path` and `glob` for `path` and `watch`;
- `files`, `lines`, `max_files` and `max_lines` for `size`;
- `path` and `role` for `owner`.

`diff` is `{"proposal","moment","rows"}` for the paths of the block `diff`, or `null` when both sets of paths are empty. `notes` holds the notes of the text output, with the same text.

### A merged pull request

`--head <rev>` reads a pull request after its merge, with the configuration of the working tree. With `--head`:

- `classify` reads the head tree, the diff, the line counts, the files of the tool and the commits of the branch at the commit `<rev>`. It does not read the working tree and `HEAD`. An untracked file and an edit that no commit holds do not count.
- The configuration and the pin come from the working tree.
- `--head` needs `--base`. The base is the merge base of `--base` and `<rev>`. No later merge base with `origin/HEAD` replaces it, and no note says so.
- With `[change] approval = "branch"`, the walk of `implements:` reads `<base>..<rev>`.

The JSON has no new field. No other command has the option `--head`.

These forms read a merged pull request:

| Merge | Command |
| --- | --- |
| A merge commit `M` | `spec-dna classify --base M^1 --head M` |
| A squash commit `S` | `spec-dna classify --base S^ --head S` |
| A rebase merge | `spec-dna classify --base <the commit before the first commit> --head <the last commit>` |

The rows `watch` and `size` read the change of the branch of the pull request ([The change of the branch](#the-change-of-the-branch)), and no other change. A merged change that waits for `finish` has no path in the diff of the default branch. Thus only `--head` reads the size of its pull request. A pull request that deleted the folder of its change has no folder at `<rev>`. Run `classify` with no slug: it reads the change with the facts of the base tree. A slug gives exit code 5.

### Exit codes

With the policy `none`, `classify` prints the note that the other change commands print, and it exits with 0. It reads the pin as `check` does ([The binary of the pin](#the-binary-of-the-pin)). The exit codes are:

- 0: `classify` printed. This holds also for a class below its proposal. `classify` never exits with 1, because [check](#check) is the gate.
- 2: usage, such as an unknown option, `--group`, or a slug that is not the name of a folder. Also `--head` with no `--base`. The message is ``--head needs --base; for a merged pull request, pass the first parent of the commit, such as `--base <rev>^1` ``.
- 3: configuration, a different version pin, a `--base` that is not a commit, or a `--head` that is not a commit. The message of `--head` follows the message of `--base`.
- 4: git error.
- 5: no folder for the slug in the working tree, or in the commit of `--head`. The message is ``no folder `<intent folder>/<slug>` for the change `<slug>`; a finished change has no proposal``.

## log

```text
spec-dna log [--since <rev>]
```

`log` lists the changes that left the default branch. A finished change leaves no folder, so the history of git is the only record of it. `log` reads each commit that deleted an `intent.md` under the folder of the `intent` layer. It uses `git log -M --diff-filter=D`, with no `--first-parent` and no `-m`. Thus a squash merge, a merge commit and a rebase merge each give one entry for one deleted file. The entry is the commit that deleted the file, and it is never a merge commit.

The status of the intent in the parent of that commit gives the result:

| Status in the parent tree | Result |
| --- | --- |
| `accepted` | `finished` |
| any other status, also `draft` | `closed` |

For each change, `log` gives the date of the commit (UTC), the result, the slug and the class. It also gives the counts of the delta lines of its spec (`add`, `change` and `remove`), the hours, the commit and the title. The counts and the class come from the parent tree too. One git process reads the messages of all the listed commits. The newest change comes first.

The hours are the last line `Hours: <number>`, `Hours: <a>-<b>`, `Hours: <number or range>, actual <n>` or `Hours: actual <n>` of the message of that commit. Spaces or tabs can be around the `,`. The line can be in any paragraph, because a host can write the messages of a squash as a list. A line with other text after the number is not such a line. `finish` prints the line, and the person or the agent that commits puts it in the message. A line that has no valid form is not counted.

The text shows `hours <estimate> actual <n>`, for example `hours 5-9 actual 4.5` (`4.5` or `5-9` for the estimate). In `--json`, `hours` is `{"low","high"}`, with equal ends for a number, and `actual` is a number. An absent value is `-` in the text and `null` in `--json`. A line with no `actual` part gives `actual -`, and the line `Hours: actual <n>` gives `hours -`. `stats --sdlc` reads the estimate only. A script that splits the text of `log` on spaces must read the new pair.

```text
2024-04-05 finished dose-limit higher-risk add 1 change 2 remove 0 hours 3.5 actual 4 3f2a9c1b7e0d Dose limit
2024-03-18 closed old-idea routine add 0 change 0 remove 0 hours - actual - 91be40d27c5a Old idea
```

`--since <rev>` limits `log` to the commits after `<rev>` (`<rev>..HEAD`). A `<rev>` that is not a commit is exit code 3.

A change has an entry only if the folder came to the default branch in an earlier commit. Assume that a pull request holds the intent, the approval and the code together. A squash merge then brings it to the default branch, and the default branch never had the folder. Then the change has no entry.

A rename of the folder out of the `intent` folder reads as a deletion, because git cannot follow the file outside of its path limit. A rename inside the `intent` folder is not a deletion. The entry comes later, under the new name.

A move of `intent.md` out of the `intent` folder does not end a change. `log` gives no entry for it, because the file still exists. For each deleted `intent.md`, `log` asks git for the diff of the commit against its first parent, with no path limit. It runs one git process for each deleted file. The deletion is a move out only if all 3 conditions are true:

1. The diff renames the deleted `intent.md` to a new path.
2. The rename is `R100`, which means that the new file has the same text. Else the front matter `aliases` of the new file holds the old id of the intent. `spec-dna mv` and `upgrade` write it. `finish` never writes it.
3. The same diff has no other record that deletes or renames a file of the change folder.

A plain `git mv` of `intent.md` is `R100`, so it is a move. A `git mv` of a whole folder out of the `intent` folder renames each file of the folder. If the folder holds a spec or a plan too, condition 3 is false: the folder left the layer, and the change ended. If the folder holds only `intent.md`, the move of the folder is the same single `R100` rename as a plain `git mv`. Thus it is a move.

A commit of `finish` that removes the spec and the plan ends the change in the same way. This applies also if it adds a near copy of the intent with the old id in its `aliases`. A near copy with no alias is not `R100`, so it does not meet condition 2.

2 cases stay as they were in 0.6.1, and both read as a move. In both, the folder holds only `intent.md`, so the commit has no other record of the folder and `log` gives no entry for that change. The first case is a commit of `finish` that adds a near copy with the old id in its `aliases`. The second case is a `git mv` of the whole folder out of the `intent` folder. A move that changes more than half of the text is no rename for git, so it ends the change.

In a shallow clone, `log` can miss the changes that the clone does not have. It prints the note `this is a shallow clone; older changes may be missing`. With `--json`, the field `shallow` is `true`. With `[change] policy = "none"`, `log` says that the change process is off and lists nothing. It warns on a pin mismatch, as `context` does.

With `--json`, the output is one object:

```json
{"changes":[{"slug":"dose-limit","class":"higher-risk","title":"Dose limit","result":"finished","delta":{"add":1,"change":2,"remove":0},"hours":{"low":3.5,"high":3.5},"actual":4,"commit":"3f2a9c1b7e0d4a11...","date":"2024-04-05"}],"shallow":false}
```

Exit codes: 0 done; 2 usage; 3 configuration, or a `--since` that is not a commit; 4 git.

## stats

```text
spec-dna stats --sdlc [--group <name>]
spec-dna stats --order [--list] [--json]
```

`stats` has 2 forms. It needs `--sdlc` or `--order`, not both. With neither, it is a usage error (exit code 2). This section gives `--sdlc`, and [stats --order](#stats---order) gives `--order`.

`stats --sdlc` prints the leading and the lagging indicators of the playbook under the playbook names. It reads the history of git and the committed files. It reads no working tree, no pull request data and no clock. The one exception is the count of the proof states. With `[evidence] reports` and a code of the group `proof` on, `stats` also reads the report files from the disk.

The command rebuilds the life of each change from the commits that touched its `intent.md`, `spec.md` and `plan.md`:

- A life ends at the commit that deleted the `intent.md`. A change that is still in the history of `HEAD` is open.
- The order of the commits is the order of the ancestry, not the order of the dates.
- A span that would be negative is not counted.
- The durations use the committer dates.
- A rename of the folder inside the `intent` folder keeps the life under the new name.
- A move of `intent.md` out of the `intent` folder does not end the life, because the file still exists. `stats` drops that life: it is not finished, closed or open. The [`log`](#log) section gives the 3 conditions of a move out. It also gives the 2 cases that read as a move although the folder left the layer.

| Play | Kind | Indicator | Value |
| --- | --- | --- | --- |
| Plan | leading | Time from first conversation to a committed `intent.md` | The median days from the first commit of the folder to the first commit that sets `accepted`. The conversation is not in git. |
| Plan | lagging | Survival rate | The percent of intents that are `accepted` rather than `closed`. A deleted intent counts as in `log`. A draft that is still open does not count. |
| Design | leading | Time between the `intent.md` commit and the `spec.md` commit | The median days from the first commit of the intent to the first commit of the spec. |
| Design | lagging | Requirements rework after build starts | The mean of the `spec.md` commits after the first `plan.md` commit, for each change that has a spec and a plan. |
| Build | leading | Time from plan approval to the merged pull request | The median days from the first commit that sets the plan `approved` to the commit that deleted the folder. It counts finished changes. |
| Build | leading | Share of changes that merge from the first implementation pass | `n/a`: it needs pull request metadata. |
| Build | lagging | How often the merged diff still matches the committed `plan.md` | The percent of finished changes whose diff has no path that SD913 reports for the scope of the plan. |
| Build | lagging | Hours of work per finished change | The median of the hours of the finished changes. The hours are the estimate of the last line `Hours: <number>`, `Hours: <a>-<b>` or `Hours: <estimate>, actual <n>` of a commit message. It is the message of the commit that deleted the `intent.md` (the commit that [`log`](#log) lists). The actual hours of the line are not read here. A range counts as its midpoint. Unit `hours`. The count is the number of finished changes that have such a line. The note gives the total (a range `<low>-<high>` if a change has a range). A change with no line does not count. |
| Build | lagging | Rework cycles per change | `n/a`: it needs pull request metadata. |
| Test | leading | The eval pass rate over time | The `pass_rate` of the newest result file in `<[evals] dir>/results`, in percent. `n/a` without `[evals]`. |
| Test | leading | How long a production incident takes to become a permanent eval | The median days from the commit that added an incident to the commit that added the eval that its `Eval` section names. `n/a` without `[evals]`. |
| Test | lagging | Regressions caught in CI against regressions found in production | `n/a`: it needs the incident tracker. |
| Test | lagging | Share of requirements with partial evidence only | The base is the requirements in the tree of `HEAD` that need evidence (an `active` `requirements`, `interface` or `rule` document). The value is the percent of them that have a partial `covers:` tag and no full evidence. Unit `percent`. The count is the number of such requirements, and the note gives the partial and the bare count. `n/a` if the tree has no active requirement, or if `[evidence] tests` is empty. |
| Maintain | leading | Time from band breach to an `intent.md` in the triage queue | `n/a`: spec-dna has no bands. |
| Maintain | lagging | Repeat incidents of the same class | `n/a`: an incident has no class field. |
| Deploy | both | The other indicators of the playbook | `n/a`: they need CI logs, telemetry or an incident tracker. |

The commit that "deleted the folder" is the first-parent commit of the deletion. For a merge commit it is the merge commit, and for a squash merge it is the squash commit. A rebase merge shows only its last commit. For such a change the time and the diff can be smaller than the real ones.

The diff of "the merged diff still matches the plan" is the diff of that commit against its first parent. The scope is the scope of SD913 for the approved plan of the parent tree. It has the folder, the `Files` patterns, the `Files:` paths of the tasks, and the documents that the delta and `Interfaces` name. These rules apply to the scope:

- `stats` reads the last tree of the life in the history.
- A squash merge keeps no commit of the branch, so `stats` cannot see a plan that the pull request added or edited.
- When one commit finishes more than one change, the scope is the union of their scopes, as SD913 reads the changes of one diff.
- `stats` finds the document of an id by its place under each root, and it does not read aliases.
- A generated index is in scope.
- A change with no plan is not counted.

A shallow clone can miss old changes, so each indicator that it computes from the history has this note in `reason`. The eval pass rate reads only the tree of `HEAD`, so it has no note. An indicator with no data has no value, and the reason says what is missing.

`--group <name>` counts only the changes that are in the group. A group is a name of `[groups]` and its areas. A change is in the group by the rule of [status](#status). The areas come from the last tree of the change. An unknown group is a usage error (exit code 2).

With `[change] policy = "none"`, `stats` says that the change process is off and gives no indicator. It warns on a pin mismatch.

`stats` also counts the requirements of the active documents of `HEAD` for each proof state ([Proof levels and the proof debt](config.md#proof-levels-and-the-proof-debt)). The text has the line `proof: reliable 0, passed-once 1, verified 2, tagged 40, owed 1, none 3`. The line appears only when both of these conditions are true:

- a code of the group `proof` is on (not in `lite`, unless a rule turns one on);
- a requirement is owed or `[evidence] reports` is set.

A project that uses neither gets the output of 0.7.1.

With `--json`, the object `proof` follows `indicators`. It is there only when a requirement has a `proof-owed` marker, or when a code of the group `proof` is on and `[evidence] reports` is set. It has one count for each state: `reliable`, `passed_once`, `verified`, `tagged`, `owed` and `none`, and the key `reports_read` after them.

With `[evidence] reports` and a code of the group `proof` on, `stats` reads the reports from the disk and binds the tags, as `check --reports` does. It does this to tell `reliable` and `passed-once` from `tagged`. The tags come from `HEAD`, and the lines of the test files and the stamps of the reports come from the working tree. So `stats` binds the reports only when the code tree of the working tree has the hash of the code tree of `HEAD`. Else it reads no report and counts each full tag as `tagged`. The text line then ends with `; no report read: the working tree has code edits that HEAD does not have`.

`reports_read` is `true` when `stats` read the reports, else `false`. In `lite`, `stats` reads no report. A report that is missing, stale or unreadable gives no finding in `stats`: its tags are `tagged`. A folder of reports that cannot be read is no report, and it is no error. With the policy `none`, the output has no `proof`.

These values read the tree of `HEAD`, not the working tree, so a file that is not committed does not count:

- the 2 leading Test indicators;
- the share of partial evidence;
- the count of the proof states.

The 2 leading rows are `n/a` with the reason "the configuration has no [evals] table" if the configuration has no `[evals]`. `--group` does not change them, because a result file, an incident and a requirement belong to no change. The share of partial evidence needs no `[evals]`, and a shallow clone adds no note to it.

The pass rate reads each `*.json` file that is directly in `<[evals] dir>/results`.

- A file is a complete result when it has a string `started`, a number `pass_rate` from 0 to 1, and `"stopped": null`.
- A run that the cost cap stopped has no pass rate, so its file is not complete.
- The value is the `pass_rate` of the file with the latest `started`, in percent.
- The count is the number of complete files.
- The note names the `started` of the newest file and the number of files that the indicator skipped.
- If there is no complete file, the reason says to run `spec-dna eval run --out <[evals] dir>/results` and to commit the file.
- The project keeps the files, so they are the history of the pass rate.

The time pairs each `incident` document of `HEAD` with an eval file.

- The eval file is the first path `<[evals] dir>/<id>.json` that is a file of `HEAD`. The path is in the section `Eval` of the incident, also in its subsections.
- The case and the level of the heading `Eval` do not matter.
- A link such as `../../evals/x.json` or `/evals/x.json` names the path.
- A path that continues a longer path on its left, such as `docs/evals/x.json`, does not count.
- The span is the days from the oldest commit that added the incident to the oldest commit that added the eval file. The order of the ancestry decides which commit is the oldest.
- A span below 0 does not count.
- The value is the median, and the count is the number of incidents with a span.
- The text line says "result files" and "incidents" for the count, not "changes".

The text output has a summary line, then one line for each indicator. A value that has a note gets a second line that starts with `note:`. An indicator that git cannot give shows `n/a` and its reason:

```text
4 changes in the history: 2 finished, 1 closed, 1 open
Plan lagging: Survival rate: the share of intent.md files that are accepted rather than closed: 66.7 percent (3 changes)
Build leading: Share of changes that merge from the first implementation pass: n/a (it needs pull request metadata)
```

With `--json`, the output is one object with the 16 indicators of the table, in its order. The table of 0.6 had 15 rows, so a script reads a row by its `name`, not by its place:

```json
{"indicators":[{"play":"Plan","kind":"lagging","name":"Survival rate: the share of intent.md files that are accepted rather than closed","value":66.7,"unit":"percent","count":3,"reason":null},{"play":"Build","kind":"lagging","name":"Rework cycles per change","value":null,"unit":null,"count":null,"reason":"it needs pull request metadata"}]}
```

- `value` is a number with 1 decimal, or `null` for an indicator with no value. The row of the hours has up to 2 decimals and no zero after the last digit (`2.25`, `3.5`, `6`).
- `unit` is `days`, `percent`, `commits per change` or `hours`.
- `count` is the number of changes that the value counts. For the 2 leading Test indicators, it is the number of result files and incidents. For the share of partial evidence, it is the number of requirements that need evidence. It is `null` for an indicator that git cannot give.
- `reason` is `null` for a full value. Each `null` value has a reason.

Exit codes: 0 done; 2 usage or an unknown group; 3 configuration; 4 git.

### stats --order

`stats --order` shows how ordered a corpus is. It reads the files of the working tree and git, as `check` and `context` do. So a change that is not committed counts. It uses no model. It has no threshold, and its exit code is no gate. It has no `--group`, `--since` or `--base` option.

```text
budget debt: 2 documents, 3100 characters over the hard budget
  requirements: 1 document, 2000 characters
  decision: 1 document, 1100 characters
no budget: 3 documents, 91000 characters; largest: research/survey.md (88000), research/log.md (2100), research/notes.md (900)
always served: 3 documents, 5200 characters
  each request: 1630 characters, short entries
coverage: 2 of 3 active requirements pinned by a summary (66.7 percent)
unread requirement lines: 2
```

| Line | Value | An item of `--list` |
| --- | --- | --- |
| Budget debt | The documents over the hard budget of their type, and the number of characters above it, by type. These are the documents that get SD702, SD703 or SD704 when they are compared with a base. A stub, a generated index and a document with no valid type have no budget. | The path, the characters and the budget of the document |
| No budget | The documents that no debt can reach. They are the documents of a type that has no hard budget (by default `research` and `plan`) and the documents with no valid type (SD303). A document with no valid type has no budget at all. A `[budgets.<type>]` table can give a hard budget to a type, or take it away. The line gives the number of these documents and their characters. It names the 3 largest by characters, each by its path (a tie goes by path). The line does not count a stub or a generated index. The line also prints with 0 documents (`no budget: 0 documents`). | Each document of this line, the largest first. The path and the characters of the document |
| Always served | The documents that `context` serves to each target, and their characters. These are each rule in any layer that is not inactive, with no `applies-to` or with the entry `**`, and each top file with the entry `**`. A document of a layer with `context = "on-request"` is not one of them. The line below it, `each request`, gives the characters that `context` gives these documents in each request, and the form: `in full` or `short entries` ([The share of the rules and top files](#the-characters-of-each-request)). This line has no threshold either. | The path and the characters of the document, in the order of the layers |
| Coverage | The share of active requirements that a `summary` pins. An active requirement is a requirement of an `active` document of the type `requirements`, `interface` or `rule`. A stale pin counts, and `check` reports the stale text. A summary can pin only a requirement of a source layer of the roll-up (the layer `requirements`, or the layers that [`rolls-up`](config.md#the-key-rolls-up) names). So a requirement of a `rule` or `interface` document outside these layers lowers the share, and no correct pin changes that. With no active requirement, the line is `coverage: n/a (no active requirement)`. | The id of each requirement that no summary pins |
| Unread requirement lines | The lines with a `legacy-keys` token that `check` does not read as a requirement: the data of SD806. A line counts one time, also when the SD806 message counts 2 tokens of it. Without `legacy-keys`, the number is 0. The number does not change with the severity of SD806. | The path, the line and the first token |

A character is a character of the body of a document, as for the budgets.

With `--json`, the output is one object with one key for each line:

```json
{"budget_debt":{"documents":2,"over":3100,"types":[{"type":"requirements","documents":1,"over":2000},{"type":"decision","documents":1,"over":1100}]},"no_budget":{"documents":3,"characters":91000,"largest":[{"path":"research/survey.md","type":"research","characters":88000},{"path":"research/log.md","type":"research","characters":2100},{"path":"research/notes.md","type":"research","characters":900}]},"always_served":{"documents":3,"characters":5200,"per_request":{"characters":1630,"share":4000,"mode":"short"}},"coverage":{"pinned":2,"requirements":3,"percent":66.7},"unread_requirements":{"lines":2}}
```

- `over` is a number of characters above the hard budget. `characters` is a full size.
- `per_request` is the line `each request`: `characters`, `share` (the share of `context.budget` in characters) and `mode` (`full` or `short`). It comes after `characters`, and before `items` with `--list`. The example has the share of a half. For a first tier over its share, `characters` counts the read lines of the short entries. `per_request` has no query, so it counts no section that matches.
- `percent` is `null` with no active requirement.
- With `--list`, `budget_debt`, `no_budget`, `always_served` and `unread_requirements` have an array `items`, and `coverage` has an array `unpinned` of requirement ids.
- An item of `no_budget` and an entry of its array `largest` have `path`, `type` and `characters`. `type` is `none` for a document with no valid type. With `--list`, `items` has one entry for each document of the line, so it has `documents` entries. The 3 entries of `largest` are the largest of them.
- An item of `budget_debt` has `path`, `type`, `characters`, `hard` and `over`. An item of `always_served` has `path` and `characters`. An item of `unread_requirements` has `path`, `line` and `token`.

`stats --order` warns on a pin mismatch. Exit codes: 0 printed; 2 usage; 3 configuration; 4 git.

## layer

```text
spec-dna layer add <name> [--types t1,t2] [--paths g1,g2] [--files f1,f2] [--dir d]
  [--moves-to a,b] [--moved-from a,b] [--linked-from a,b]
  [--keep forever|until-finished] [--context always|on-request]
  [--max-docs n] [--max-chars n] [--max-started n] [--stale-days n]
spec-dna layer list
```

A layer is a named set of documents ([The table `layers`](config.md#the-table-layers)). `layer add` adds one to `spec-dna.toml`. `layer list` shows the layers.

### layer add

`layer add` writes `[layers.<name>]` at the end of `spec-dna.toml`, so the new layer is last in the file order. The options give the keys of the table ([config.md](config.md#the-table-layers)): `--types`, `--paths`, `--files`, `--dir`, `--moves-to`, `--linked-from`, `--keep`, `--context`, `--max-docs`, `--max-chars`, `--max-started` and `--stale-days`. A list option takes names or globs that a comma separates. The table has only the keys that the command line gives.

`layer add summaries` with no `--types`, `--files` and `--paths` adds the layer of the type `summary`. It writes `[layers.summaries]` with `types = ["summary"]`. The other options still apply to it. In a file with no `[layers]` table, the command first writes the default graph without this layer, then the new layer ([config.md](config.md#default-graph)).

`layer add` writes the line ending of the file: a file with CRLF line endings keeps them. An entry of `--files` follows the same rule as the key `files`: a relative path inside the root, which no other layer has.

`--moved-from a,b` adds the new layer to the `moves-to` list of the layers `a` and `b`. The command edits that list in place. It inserts the new name and changes no other byte of the file, so each comment stays.

- A layer that has a `moves-to` key gets the name at the end of the list. This works for a table and for dotted keys.
- A layer with no `moves-to` key that has a table form (`[layers.a]`) gets a new `moves-to` line below its header.
- A layer with no `moves-to` key that has dotted keys or an inline table gives exit code 2. Add `moves-to` to it manually.

If `spec-dna.toml` has no `[layers]` table, the project uses the default graph ([config.md](config.md#the-table-layers)). In this case, `layer add` first writes the tables of that graph. It applies `types`: it drops the layers that hold none of the types, and the edges to them. It then adds the new layer.

The command refuses these cases with exit code 2. It writes nothing, and the file keeps its bytes:

- A cycle in the `moves-to` edges.
- A name that a layer already has.
- A type that another layer has.
- A layer in an edge (`--moves-to`, `--linked-from`, `--moved-from`) that the graph does not have.
- A `types` list that `--types` must grow and that the command cannot edit in place, such as a list on many lines.
- A value that is not valid. Examples are a name with a character other than a letter, a digit, `-` or `_`, and an unknown type. Other examples are a numeric option with a value that is not a number, and a `--dir` that leaves the root. A `--keep` or `--context` value that is not in the list is not valid. `--files` with `--dir` is not valid, and a folder that another layer has is not valid.
- A file layout where the new table has no place, for example `layers = { ... }` as an inline table of the root.

A path of `spec-dna.toml` or of the skill that is, or goes through, a symbolic link gives exit code 1 ([Writes and symbolic links](#writes-and-symbolic-links)). The command writes nothing then.

The command reads its own result before it writes it. The result must give the layers that the command expects. The command writes the skill before `spec-dna.toml`. If the folder of the skill cannot be written, it exits with code 4 and the configuration stays as it was.

With `--dry-run`, it writes nothing, not `spec-dna.toml` and not the skill. It prints what it would do (`would add layer`, `would update` the skill), then the line `spec-dna layer add: dry run; nothing written`, and no `next:` line. With `--json` and `--dry-run`, the object has the extra key `dry_run`.

If `spec-dna.toml` has a top-level `types` list, `--types` also appends each type that the list lacks. The command writes it in the same write as the layer, and each comment stays. Without a `types` key, or with an empty list, each type is valid already, and the command changes no `types` list. A list that the command cannot grow in place, such as a list on many lines, gives exit code 2. The file keeps its bytes. Add the types to the list by hand, and run the command again.

The change goes into `spec-dna.toml`. The adapter skill `.claude/skills/spec-dna/SKILL.md` lists the types of the project. Thus the command also writes the new skill when all these conditions are true:

- the new types change that list;
- the skill exists;
- the skill has no hand edit (no SD501).

It writes the skill in the same write as `spec-dna.toml`, and a line that starts with `updated` names it. Thus `check` gives no SD502 for the skill. A skill with a hand edit, or a file that spec-dna did not generate, stays as it is. The line `next: run spec-dna init ...` then comes first.

The output ends with `next:` lines, one action for each line. There are 3 lines at most:

1. With the skill written: `next: commit spec-dna.toml and .claude/skills/spec-dna/SKILL.md in a pull request of their own, and merge it (SD503)`. `check` gives SD503 for a change of `spec-dna.toml` that has other files ([diagnostics.md](diagnostics.md)). With a skill that stays: `next: run spec-dna init to update the agent skill, which lists the types of the project`, then `next: commit spec-dna.toml and the files that init writes in a pull request of their own, and merge it (SD503)`. Without a skill file, or when the types of the project do not change: `next: commit spec-dna.toml as a change of its own (SD503)`.
2. `next: run spec-dna new <first type> <id> to write the first document of the layer`. The command writes this line only when the layer has a type. A layer with `--files` holds top files, and its line has no `<id>`. After the skill is written, the line starts with `after the merge,`.

A new layer of new types and its first documents go in 2 pull requests. The first pull request holds `spec-dna.toml` and the skill. After it merges, `spec-dna new` writes the documents in a later pull request.

When the command appended types, a line that starts with `added the types` comes before the `next:` lines.

With `--json`, the output is one object. `types_added` lists the appended types. `skill_updated` is `true` when the command wrote the skill, else `false`. `next` lists the `next:` lines without their prefix.

```json
{"layer":"interfaces","level":0,"path":"spec-dna.toml","wrote_implied_graph":false,"moved_from":["intent"],"types_added":[],"skill_updated":false,"next":["commit spec-dna.toml as a change of its own (SD503)","run spec-dna new interface <id> to write the first document of the layer"]}
```

### layer list

`layer list` prints one line for each layer, in the order of the file:

- The name and the level. Level 0 is the most stable layer.
- The selection: `types`, `files` and `paths`, if the layer has them. It also gives `dir` if the file sets it.
- The edges: `moves-to` and `linked-from`.
- `keep` and `context`.
- The limits that the layer sets: `max-docs`, `max-chars`, `max-started` and `stale-days`.
- `docs`: the number of documents of the layer, and the number that each rule put there. The rules are the type of the layer (`type`), a glob of `paths` (`paths`) and a top file of the layer (`files`). A glob of `paths` comes first: a document that matches belongs to that layer, also when its type is in another layer.

A document of a type that no layer has is in no layer. A document with no type (SD303) is also in no layer. A last line gives their number. `layer list` reads the same documents as `check`. If the file has no `[layers]` table, the first line says so, and the list is the default graph.

With `--json`, the output is one object with the keys `declared`, `layers`, `documents` and `unplaced`. Each entry of `documents` has `path`, `id`, `type`, `layer` and `rule`. `layer` and `rule` are `null` for a document that is in no layer.

## mv

```text
spec-dna mv <from> <to> [--stub]
spec-dna mv <doc-id>#<key or anchor>... <doc-id or path> [--type <type>]
spec-dna mv <doc> --type <type>
spec-dna mv <doc> --split [--dry-run]
```

The first form moves a document with `git mv`. It adds the old id to the `aliases` of the document, and it changes the relative links to the document. `--stub` leaves a stub at the old path for tools that read a file by its path. The stub has the front matter `moved-to`, no id and no budget.

These rules apply to the move of a whole document:

- If the new id is an alias of the moved document, the move drops that alias, and the old id becomes an alias. The output has `(alias dropped: <alias>)`, and `--json` has the field `alias_dropped` (the alias, or `null`). A file at the new path, the id of another document or an ambiguous alias stops the move with exit code 2.
- In a mixed root, the new place can give the type ([Place gives the type](types.md#place-gives-the-type)). Then `mv` removes the `type` line. The move can change the type of the document, because the person chose the place. The output names the change: `type: intent -> roadmap (the place gives the type)`.
- If the document has requirements and the type of the new place holds none, `mv` stops with exit code 2 and changes nothing. Move the requirements first, with the second form.
- An accepted decision keeps its type. `mv` stops with exit code 2 if the new place gives another type.
- If the new type has no status, `mv` removes the `status` line. If the status is not a status of the new type (after `status-map`), `mv` writes the first status of the new type. The output names it: `status: accepted -> draft`. All other fields stay.
- If the new place gives no type, and the old type came from the old place, `mv` writes the `type` line. It does not write the line if `default-type` of the new root is that type. A move never changes a type with no line in the output.
- In a root of one type, `mv` changes no `type` and no `status` line.
- The area of the new path is its first folder under the folder of the layer of `requirements`. If it equals a name of `areas` in lowercase ASCII and differs from it in bytes, `mv` stops with exit code 2 and changes nothing. The message names the area and the name of `areas`. This also applies to the new document of a split. With an empty `areas`, `mv` checks no area.
- After the move, `mv` removes each folder that the move left empty, from the deepest folder to the highest. A folder with a file stays, and so does a folder with an ignored file. The root folder of the document stays. With `--stub`, the stub keeps the folder.

The second form splits a document of any type. It moves requirements, or whole sections with their subsections, into one of these documents:

- an existing document of any type;
- a new document. `mv` writes its front matter and its title. Its type is the type of its root, `--type`, `research` for the history of a decision, or the type of the source.

These rules apply to a split:

- Requirements move only into a requirements, interface or rule document.
- Each moved section of `HEAD` keeps its old id as an alias: `<old-id>#<anchor>` in the `aliases` of the destination.
- Each moved requirement whose id is in `HEAD` gets an inline marker `<!-- aliases: ... -->` with that id, and with each other name of it in `HEAD` through an alias of the document. A key that is new in the uncommitted change gets no alias.
- The rows of `companion-sections`, such as a coverage table, move with their requirements. If a row names a key that moves and a key that stays, `mv` refuses the move.
- Each moved section leaves its heading in the source, with a one-line pointer to its new place.
- Links to a moved key or section follow it. This rule also applies in accepted decisions: SD405 [allows the destination of a rename](diagnostics.md#the-links-of-a-locked-text).
- A decision keeps its locked text. Only its amendment and history sections move, into a research document. `mv` lists the moved amendments that can change the outcome. These amendments are candidates for a new decision that supersedes the old one.

Before `mv` changes a file, a preservation check compares the result with the current tree:

- each requirement has the same hash (without link destinations);
- each requirement id resolves to the same requirement;
- the locked text of an accepted decision does not change, and each of its link destinations is the old one or the one of the rename (SD405);
- there is no new error.

If a check fails, `mv` changes nothing. It names each requirement that the move changes, and it exits with code 1.

The move of a whole document checks the same rule of SD405 before it writes.

`mv` does not write or move through a symbolic link. This rule applies to each form of `mv`, to `--dry-run` of `--split` and to `index`. If a path that `mv` writes is, or goes through, a symbolic link (for example, a layer folder that is a link to a folder outside the repository), or leaves the repository, `mv` names the path and exits with code 1. It changes no file and no index entry.

`mv`, `index` and `adopt` write each file through a new temporary file next to it, with a name that no file has, and then rename it. A link or a file at an old temporary name, such as `<name>.spec-dna.tmp`, does not take the text and does not change.

The check does not count SD641 and SD642, because a move can change what a summary must pin. `mv` writes no pin. It prints one line that names each roll-up document that the move makes stale, for example ``roll-up: the move changes the frontier of summaries/a, summaries/b``. The line also says what to do next. `--json` has the list `summaries`, only if the list is not empty.

A move inside one area makes no summary stale, because each pin resolves through the alias and the hash stays. A move to another area makes stale the summary of each area that the move leaves or enters. Edit each such summary, then run `refresh` ([refresh](#refresh)).

The third form changes the type of one document. In the second form, `--type` is the type of a new destination.

- It writes the type, and it adds a level 2 heading for each section that the new type requires and that the document does not have, such as `## Rules` for a rule. The heading goes below the title, before the first text.
- The place of a file can give its old type. Then the file moves to the folder of the layer of the new type, the old id becomes an alias, and the relative links follow the file. A file whose place gives no type stays, and `mv` writes its `type` line.
- The status stays. A document with no status gets the first status of the new type.
- For a document in force, SD205 accepts only the directions of [its table](diagnostics.md#a-type-change-that-sd205-accepts). Another direction gives a new SD205, so `mv` writes nothing. In the profile `lite`, SD205 is a warning, and `mv` writes such a change unless another new error follows.
- A root of one type is a place that gives the old type. The file moves to [another root](#the-new-root-of-a-type-change).

Before `mv` changes a file, it checks the planned tree against the current tree. Each id, alias and requirement resolves to the same target. Each requirement that the new type adds is a list item of the text. The locked text of each accepted decision stays, and an accepted decision keeps its type. There is no new error of `check`, for example SD702 for a document that is not in force and is over the budget of the new type, or SD203 for a bold list item whose key is not a slug. If a check fails, `mv` changes nothing and exits with code 1. The check does not run the change checks, such as SD917 and SD921: run `check` after the command.

With `--json`, the field `kind` is `type`. A type change prints one line for each change, such as `type: procedure -> rule`. The object has these fields, in this order: `kind`, `from`, `to`, `alias`, `files`, `alias_dropped` (the dropped alias, or `null`), `type` (the new type), `lines` (a list of the lines of the change, as the text prints them) and, only if the list is not empty, `summaries`.

### The new root of a type change

A root of one type cannot hold another type, so the file moves. `mv` takes the first root that can hold the document. The mixed roots come first, in the order of `spec-dna.toml`, then the roots of the new type. `mv` never edits `spec-dna.toml`.

The path in the new root follows these rules:

- A mixed root takes the file into the folder of the layer of the new type. A root of the new type takes it at its top.
- The path below the old root stays. For example, `docs/procedures/release.md` becomes `docs/rules/release.md`.
- If another document would have the same path, the folders of the old root come first in the path: `docs/rules/procedures/release.md`. A `README` or `index` file at the top of a root also gets these folders, so it does not become the `README` of a layer. Below a layer of `requirements`, such a folder is an area.

The document keeps what the old root gave it:

- The status stays. `mv` writes a `status` line if the new root does not give the same status. It writes the status itself for a word that only the `status-map` of the old root reads.
- The old id stays as an alias. An old id that names 2 documents or more (SD201) is no alias. It names another document after the move, and the output says so. Move that other document only after this change is merged. In the same change, `check` reads the old id as that document and gives SD205.
- The new type decides the required sections of the new root.

`mv` stops with exit code 2 in these cases:

- The project has no mixed root and no root of the new type. Add `[[roots]]` with `type = "mixed"` in a change of its own.
- The layer of the new type has no folder, or the new path is excluded from the roots.
- The new root has no `legacy-keys` pattern for a requirement key of the document. Add the pattern to that root.

### The forms of a link destination

`mv` changes a link destination in a document that moves, and in a document that links to the moved file or section. The same rules apply to the moves of `mv <doc> --type`, `mv --split` and `adopt`. A destination is read in these forms:

- in angle brackets, also with a space: `[x](<../a b.md>)`;
- with percent-encoding in any case of the hex digits (`%20`, `%2F`, `%2f`, `%C3%A9`);
- with an anchor: `[x](a.md#steps)`;
- with a title: `[x](a.md "t")` and `[x](<a.md> 'title')`;
- as a reference definition: `[x]: <a.md>` and `[x]: a.md "t"`;
- as an image: `![i](a.md)`;
- with parentheses in the name: `[x](a(1).md)` (balanced parentheses), `[x](<a(1).md>)` and `[x](a%281%29.md)`.

`mv` reads as a link what `check` reads as a link. It finds each destination with the reader of Markdown that `check` uses, and with no reader of its own. So it follows the forms that Markdown allows, such as:

- a destination on the line after `[x](` or after `[r]:`, also in a block quote (`>`, also `> >`) or in a list item, and a tab after `[r]:`;
- a reference definition in a block quote or in a list item, and after a lone CR;
- a backslash escape in the destination: `[x](a\(1\).md)`, `[x](a.md\#steps)` and `[x](a.md\?q=1)`. `check` reads `\#` and `\?` as the start of the anchor or of the query, and so does `mv`. An escaped `\#` or `\?` of an anchor or a query that `mv` does not change stays as it is. The new path keeps the escape style of the old path where it can, and it has a `%` code where it cannot. The link resolves in each case. `mv` writes the anchor of a moved section with no backslash. A leading `./` of the old path does not stay: the new path is written with no `./`.

A text that looks like a link in a code span, in a code block (a fence of 3 or more backticks or tildes, or an indent of 4 spaces) or in an HTML block is no link, so `mv` does not change it and does not list it.

If `check` reads a link and `mv` cannot find the bytes of its destination, and the move would change that link, `mv` does not skip it. It stops with exit code 1, names the file, the line of the source document and the destination, and changes no file. An example is a destination with an HTML entity (`a&amp;b.md`). Write the link in a plain form, and run the command again. In the locked text of an accepted decision, this stop applies too.

`mv` decodes the destination to a path before it compares the path with the moved file. It writes the new path in the style of the old destination: it keeps the angle brackets, the anchor and the title. If the old destination has percent-encoding, the new path has it too, with the case of the old hex digits and `%2F` for each slash if the old destination has `%2F`. A character of the new path that needs no escape stays as it is. A new path with a space gets `%20` in a destination with no angle brackets.

In the locked text of an accepted decision, a destination in each of these forms is a rename in the same cases as a plain destination. `mv` changes a destination that does not name the moved file or section in no byte.

If a document that `mv`, `index`, `history`, `finish` or `refresh` must read as text is not valid UTF-8, the command stops with exit code 4 and names each path. For `refresh`, this holds for the documents that you name or that `--all` takes. `refresh <id> --holds` does not stop for a summary of that document that is not valid UTF-8, unless you name the summary. It changes no file. A write would change each byte that is no UTF-8 into the replacement character (U+FFFD). Convert the file to UTF-8, commit, and run the command again.

A new line that `mv` writes in a document has the line end of that document. If each line of the document ends with CRLF, each new line has CRLF. A document with LF only, with a mix of line ends, or with a lone CR keeps its line ends. This holds for `mv <doc>`, `--type`, `--stub`, a section move and `--split`.

If a document that `mv` must edit starts with a byte order mark (BOM), the command stops with exit code 4, names the path and changes no file. This covers the moved document, the document of a type change, the destination and the source of a section move, and each document whose link the move changes. The reader of the front matter does not read a front matter after a BOM, so an edit would damage the file. Remove the BOM, commit, and run the command again. A BOM file that the move does not edit is no reason to stop.

### Split a document by its sections

The fourth form splits one document by its level 2 sections ([ADR 0047](adr/0047-budget-debt-and-the-split-of-a-document.md)). It takes one document and no destination.

- Each level 2 section, with its subsections, is one part. Each part moves into a new document `<file name>-<anchor>.md` beside the source, with a number if the name is taken. The move is the one of the second form.
- A new document gets the headings that its type requires and that the section does not have, such as `## Rules` for a rule.
- A decision gives only its amendment and history sections. They move into research documents in the folder of the layer `research`.
- A section of `companion-sections` is no part, because its rows move with their requirements. A section that is empty, or that holds only the pointer of an earlier move, is no part.
- The command prints one line for each part, with its characters, then the size of the source before and after. It marks each size over the hard budget. It asks no question: run it with `--dry-run` first to read the parts. `--dry-run` runs the same checks and writes nothing.
- It checks all parts before it writes a file. If a check fails for one part, it changes nothing and exits with code 1. So does a document with no section to move.
- A part is a text on its own. A reference that a part uses (`[x][k]`) needs its definition (`[k]: a.md`) in the same file. If the definition is in another section, the command copies it, with its destination for the new place, to the end of each file that uses the label. A footnote (`[^1]`) is the same: the command copies its definition with its continuation lines.
- The reader of Markdown compares labels with case folding (`Straße` and `STRASSE` are one label) and one space for each run of white space, and `mv` uses the same rules. If a label has 2 definitions, the first one wins in the source, and the copy in each part is that one. The part gets the same destination that it had in the source.
- If a text moves into a document that has the same label with another destination, the command stops with exit code 1, names the label and the 2 files, and changes no file. With the same destination, it copies nothing. A reference that the command cannot put right stops the move in the same way.
- A section that has a twin with the same heading (`## Same` two times) has an anchor of its own in the source (`same-1`). In its new part it has the anchor that its heading has there (`same`). The pointer and each link that the command writes use that anchor.
- A new part of the type `research` has a line that says where the part was split from: `This text was split from [Big](big.md). The rest of the text is there.` A part of another type has no such line.
- To choose other parts or other names, use the second form.
- `--split` with a second argument, `#`, `--type`, `--stub` or `--json` is exit code 2. So is `--dry-run` with another form of `mv`.

In `strict`, a part that is over its hard budget is a new error SD704.

## refresh

```text
spec-dna refresh <id>... [--holds] [--base <rev>] [--dry-run] [--json]
spec-dna refresh --all [--base <rev>] [--dry-run] [--json]
```

`refresh` writes the field `rests-on` of a roll-up document: a `summary`, or a `system` or `product` document that has the field ([Summary](types.md#summary)). It writes the frontier of the document with the current hashes and the canonical ids, sorted by id. The frontier has each item of the source layers ([The source layers](types.md#the-source-layers)): the requirements of an active document, each accepted decision and each research document of a layer that `rolls-up` names.

It changes the front matter only: the other fields, the body and the line endings stay. A summary that has no `rests-on` gets the field. An `<id>` can be an alias. A summary whose path names no area (SD644), also one outside the folder of its layer, gives exit code 2. The reason is that no pin can fix its path.

The guard: `refresh` refuses a document when both of these conditions are true:

- it has a stale pin (SD641), a pin that is missing (SD642) or a changed research note (SD647);
- its text is the text of the base.

`refresh` writes nothing for it, it names the stale pins, and the exit code is 1. The text is the text without link destinations and without the front matter, so a change of white space does not count. The base is the base of the change checks: the merge base of `--base` and `HEAD`, or `HEAD`.

A document that the base does not have has no guard. A `system` or `product` document that gets its first `rests-on` has no guard too, because the base copy has no pins. So the guard turns a refresh with no text change into a named claim, and an edit of the text is the way to refresh.

- `--holds` writes the pins of a refused document. The person or the agent says that the text still holds, for example after the fix of a typo in a requirement. The diff then shows a changed front matter and an unchanged body, and `check` gives SD645. `--holds` on a document that the guard does not refuse changes nothing: the document is refreshed.
- `--all` takes each roll-up document that has a finding, with the guard, and it lists each refused document. Thus its output is also the list of the work. A document with no finding is not listed and not changed. A summary of no area (SD644) is not in the list. `--all` with `--holds` is a usage error, so that a claim names each document.
- `--dry-run` writes nothing. The output says `would refresh` and `would hold` in place of `refreshed` and `held`.

The guard stops a silent refresh. It does not check that a new text is true, or that it is about the changed requirement: a one-word edit passes the guard. After one edit against the base, each later refresh of that document in the same branch passes the guard. Only a reader can check the meaning: the acceptor or the owner. A summary is no artifact of a change, so it has no status and no approval commit. The merge of the pull request covers the edit and the claim, and SD645 shows each claim.

`refresh` checks all ids before it writes a file. A refusal is for one document: the command refreshes the other documents, lists the refused ones, and exits with 1. The output has one line for each document:

```text
refreshed summaries/valves: 3 pins (1 added, 0 changed, 0 removed)
held summaries/sensors: the text did not change (SD645 shows it)
refused system: its text is the text of the base, and these pins are stale: `summaries/valves`; ...
```

A document that is current is `refreshed` with 0 added, 0 changed and 0 removed, and its file stays as it is. With `--json`, the output is `{"refreshed":["<id>",...],"held":["<id>",...],"refused":[{"id":"<id>","pins":["<pin>",...]}]}`. A `pins` entry is a pin without its hash.

The exit codes are:

- 0: done.
- 1: the guard refused a document.
- 2: usage (also `--all` with `--holds`, no id and no `--all`, and an id that is not a roll-up document).
- 3: configuration, or a different version pin, or a `--base` that is not a commit.
- 4: git or file error.
- 5: an id names no document.

## history

```text
spec-dna history <doc-id> [<to>]
```

`history` moves the history sections of a document into a research document. The history sections are the `history-sections`, and the amendment sections of a decision. `history` leaves a pointer for each section, and it adds a backlink. The default destination is `<name>-history.md` next to the document, in a mixed root.

If no layer has the type `research`, `history` stops with exit code 2 and changes nothing. The message gives the command to run: `spec-dna layer add research --types research`. A new project of the small graph has no `research` layer. `mv` does the same for any type of a new document that no layer has.

## index

```text
spec-dna index <dir or file> [--replace]
```

`index` writes a generated index of the documents under a directory. The index has one row for each entry, with its name, title and status. A cell with no text, such as a missing status, is written as `| |`. `--replace` replaces a file that a person keeps manually, also a file that git ignores: without it, `index` stops with exit code 2 and changes nothing, because the text of an ignored file is in no commit. Then the links to a section of the old file that names an entry go to the entry. `check` reports a stale or manually edited index (SD610).

The new destination is no rename, so `index` does not write it into the [locked text](diagnostics.md#the-links-of-a-locked-text) of an accepted decision. The link stays, and `index` prints a `note:` line that names the file, the line and the destination. With `--json`, the line goes to stderr. `index` does not replace an accepted decision: it changes nothing and exits with code 1.

`index` gives the file the type of its place, as `check` reads it. The type is one of these:

- the `type` line that the old file keeps;
- the type of the root;
- the type of the layer folder;
- the `default-type` of the root.

`index` writes the first status of the type before the line `generated` when all these conditions are true:

- that type needs a status;
- the old file has none;
- the root gives none.

That status is `draft`, or `proposed` for a decision. A status that the old file has stays. A root with `default-type` and `status` gets no line.

If the place gives no type (for example `index docs` in a mixed root with no `default-type`), `index` stops with exit code 2 and writes nothing. The message is ``the place `<dir>` gives no type; index a folder of a layer, or set `default-type` of the root``. The folder of a layer can hold more than one type, such as the `intent` folder (`intent`, `spec` and `plan`). For such a folder, the message names the layer and its types, because the folder gives no single type. The index that `finish` writes again follows the same rule, and for a place with no type it keeps the front matter as it is.

## eval

```text
spec-dna eval run [<id>...] [--runs <n>] [--min-pass-rate <r>] [--max-total-usd <n>] [--out <dir>] [--dry-run] [--isolate] [--harness <arm>]
spec-dna eval run --ab <skill|all|agents-line|accept> [--harness <arm>] [--runs <n>] [--max-total-usd <n>] [--out <dir>] [--dry-run] [--isolate | --no-isolate] [--resume <result file>] [--json]
spec-dna eval run --arms <arm>[,<arm>[,<arm>]] [<id>...] [--runs <n>] [--max-total-usd <n>] [--out <dir>] [--dry-run] [--resume <result file>] [--json]
spec-dna eval pack
spec-dna eval verdict [--release] [--json]
spec-dna eval verdict --compare <treatment>,<control> <result file>... [--json]
spec-dna eval records <result file>
```

`eval run` tests the agent setup of the project ([ADR 0008](adr/0008-harness-and-evals.md)). It starts the headless agent of the Claude Code adapter (`claude -p`) on a copy of a fixture. Then it runs the checks of the eval. It needs the table `[evals]` in `spec-dna.toml`. `eval` with no subcommand, or with another subcommand than `run`, `pack`, `verdict` and `records`, is a usage error. [evals.md](evals.md) is the guide to the start, the cost and the CI job.

spec-dna itself makes no network call. `claude` makes network calls, and each run costs money. A pin that differs from the version of the binary stops the command, as it stops `check`. The runner has no time limit of its own. In CI, `timeout-minutes` of the workflow limits the job.

[evals.md](evals.md) gives the eval file, the steps of a run, the command of `claude`, the output and the result file.

### Options

| Option | Meaning |
| --- | --- |
| `<id>...` | The evals to run |
| `--runs <n>` | Replaces the `runs` of each selected eval and `[evals] runs`. An integer from 1 to 100 |
| `--min-pass-rate <r>` | Replaces `[evals] min-pass-rate`. A number from 0 to 1 |
| `--max-total-usd <n>` | Replaces `[evals] max-total-usd` for the cap. A number above 0 |
| `--out <dir>` | Writes the result to `<dir>/eval-<YYYYMMDD>T<HHMMSS>Z.json` (the UTC time of the start). If the file exists, the name gets the next free suffix from `-2`. `<dir>` is relative to the repository root, and `eval run` makes it before the first run, so a bad value stops the command before any cost. It cannot be `[evals] dir`, because the check SD506 reads each `*.json` file there. For example, use `<[evals] dir>/results` |
| `--dry-run` | Checks the evals and prints each eval with its runs and the estimate. It starts no process, and writes no file. Exit code 0, or 3 if the estimate is above the cap |
| `--isolate` | Adds `--setting-sources project --strict-mcp-config`, so a run does not load the user and local settings or the MCP servers of the person. It is off by default, so CI and a laptop run the same command. A test with `claude` 2.1.325 (probe P2 of the design page) showed the effect. The flag removes the user skills, the user agents and the plugins that the user settings enable. The test found no trace of the user `CLAUDE.md`. This proof is weak, because it uses the answer of the model. The flag keeps the plugins that `CLAUDE_CODE_PLUGIN_DIRS` names. To remove these plugins, unset the variable before the command. `--strict-mcp-config` removes the MCP servers of the account of the person. A clean `CLAUDE_CONFIG_DIR` also removes the login |
| `--json` | Prints the result as one JSON object, and no text |
| `--ab <target>` | Runs the evals of the pack in 2 arms, with the skill and without it. See [eval run --ab](#eval-run---ab) |
| `--harness <arm>` | Gives the copy of each run a harness arm (`none`, `lean`, `lean-no-advisor`, `full` or `project`) in place of the harness files of the project. It isolates the runs, so `--no-isolate` with it is a usage error. See [eval run --arms](#eval-run---arms) |
| `--arms <arm>[,<arm>[,<arm>]]` | Runs the plain evals in 1 to 3 harness arms, in waves. See [eval run --arms](#eval-run---arms) |

### Exit codes

| Code | Meaning |
| --- | --- |
| 0 | The pass rate is at least `min-pass-rate`. Also `--dry-run` |
| 1 | The pass rate is lower |
| 2 | Usage error: a bad option value, an unknown id, `--out` that is `[evals] dir`, or no `run` subcommand. Also an unknown harness arm, no arm or more than 3 with `--arms`, or `--arms` with `--ab`. Also `--no-isolate` with `--arms` or `--harness`. Also the target `accept` with no harness arm (`--harness lean`, `lean-no-advisor` or `full`). Also the target `accept` when `python3` has no module `tomllib` |
| 3 | No `[evals]` table, an invalid eval file (also `change` with no `branch`), no eval, or an absent `check.sh`. Also a different version pin or an estimate above the cap. Also a stop by the cap or by the floor of free space ([evals.md](evals.md#free-space)). Also a `claude` that is absent or cannot start |
| 4 | A git or file error of `eval run` itself: the temporary folder, the copy, the base commit, the commit of the change or the result file |

A plain `eval run` with `--harness` keeps the meaning of exit code 1: the pass rate is below `min-pass-rate`. A run of `--arms` gives no pass rate, so it never exits with 1.

### eval run --ab

`eval run --ab <target>` measures a skill against no skill ([ADR 0016](adr/0016-skill-evals.md)). The target is a skill, `all`, `agents-line` or `accept` (the 5 evals of the acceptance record). The target `accept` needs a harness arm and `python3` with `tomllib`. Both arms have the same tools, with no tool `Agent`, and its result decides no verdict ([evals.md](evals.md#the-evals-of-the-acceptance-record)). `--ab` and `--arms` print the pin that they write into the copies on the standard error.

`--ab` reads the pack in `<[evals] dir>/pack/`, and runs each eval in the arms `with` and `without` in pairs. It writes `<[evals] dir>/results/skills-<YYYYMMDD>T<HHMMSS>Z.json` (or in the folder of `--out`). The result has the pass rates, the costs, the difference and the cost ratio with a 90% interval, and a verdict. [evals.md](evals.md#the-pack-and-the-measure-of-a-skill) gives the arms, the rules of the verdict and the result file.

`--ab` accepts `--runs`, `--max-total-usd`, `--out`, `--dry-run`, `--json`, `--isolate` (the default), `--no-isolate` and `--resume <result file>`. `--resume` continues a result file of the same target: it skips the pairs that the file holds, and it writes one merged file. `--resume <file> --runs <n>` with `n` above the `runs` of the file adds runs to each eval. The result has the key `runs`. `--resume` rejects a lower `--runs`, and `--runs` with a file that kept the runs of each eval.

SIGHUP, SIGINT and SIGTERM write the partial result, with `"stopped": "interrupted"`, and exit with 129, 130 and 143. An estimate above the cap does not stop the command. The command prints a note and starts, and the check before each run stops it at the cap. `--dry-run` prints the estimate also when it is above the cap, and exits with 0. `--min-pass-rate` with `--ab` is a usage error. `--ab` needs `<[evals] dir>/check.sh`.

The runner excludes an attempt that the API refuses (401, 403, 429, a 5xx status or a page of Cloudflare). No result counts it, and the runner tries it again after 60, 120, 240, 480, 960 and 1,920 seconds. The variable `SPEC_DNA_EVAL_BACKOFF` (an integer from 0 to 3,600) sets the first wait in seconds. After the last wait, the command stops with `"stopped": "api-error"` and writes the partial result.

| Code | Meaning of `eval run --ab` |
| --- | --- |
| 0 | The target is complete, with any verdict. Also `--dry-run`, also with an estimate above the cap |
| 2 | Usage error: no target, more than one target, an unknown target, `--min-pass-rate`, or a bad value of `SPEC_DNA_EVAL_BACKOFF`. Also an unknown harness arm, `--no-isolate` with `--harness`, or a `--resume` file that has another harness |
| 3 | No `[evals]` table, an invalid file of the pack, no eval for the target, or an absent `check.sh`. Also a different version pin. Also a stop by the cap, a stop by the floor of free space or a stop by `api-error`. Also a `claude` that is absent or cannot start |
| 4 | A git or file error: the temporary folder, the copy, the base commit or the result file. After the first run, the command writes the partial result (`"stopped": "error"`) before it exits |
| 129, 130, 143 | SIGHUP, SIGINT or SIGTERM. The partial result is written first |

### eval run --arms

`eval run --arms <arm>[,<arm>[,<arm>]] [<id>...]` runs the plain evals of `[evals] dir` in 1 to 3 harness arms ([ADR 0030](adr/0030-harness-arms-time-record-and-verdict-floor.md)). With 1 arm, each wave runs each eval once in that arm, so the arms of one eval can run as separate commands. An arm is `none`, `lean`, `lean-no-advisor`, `full` or `project`. Since 0.11.0, `lean-no-advisor` writes the same files as `lean`, because no harness has an advisor. The runner writes the harness of the arm into the copy of each run.

It also passes `--model` and `--effort` of the orchestrator of `lean` to each arm, also `project`. It runs in waves: wave `r` runs each eval once in each arm, and the order of the arms rotates by `(eval index + r) mod arms`. It writes `<[evals] dir>/results/arms-<time>.json`, with one side for each arm of each eval and run.

A stop by the cap or by the floor of free space keeps the complete waves. The command accepts `--runs`, `--max-total-usd`, `--out`, `--dry-run`, `--json` and `--resume <result file>` (the same arms in the same order, and the evals of the file). It always isolates the runs. [evals.md](evals.md#harness-arms) gives the arms, the result file and the records.

| Code | Meaning of `eval run --arms` |
| --- | --- |
| 0 | Each planned run is done. Also `--dry-run`. The command never exits with 1, because it gives no pass rate |
| 2 | Usage error: an unknown arm, no arm or more than 3, an arm twice, or `--arms` with `--ab` or `--harness`. Also `--min-pass-rate`, `--no-isolate` or an unknown id. Also an id that the `--resume` file does not have, or a `--resume` file with other arms |
| 3 | No `[evals]` table, an invalid eval file, no eval, an absent `check.sh`, or a different version pin. Also a stop by the cap, by the floor of free space or by `api-error`. Also a `claude` that is absent or cannot start |
| 4 | A git or file error. The command writes the partial result before it exits |
| 129, 130, 143 | SIGHUP, SIGINT or SIGTERM. The partial result is written first |

### eval pack

`eval pack` writes the 62 evals of the pack and their fixtures to `<[evals] dir>/pack/`. It writes each file once, and it keeps each file that exists. The output has one line `wrote <path>` or `kept <path>` for each file. With `--json` it prints `{"written":[...],"kept":[...]}`. Exit code 0, 3 for no `[evals]` table, or 4 for a write error. It takes no argument and no other option.

### eval verdict

`eval verdict` prints one line for each of the 11 skills and for `agents-line`. The line gives the name, the verdict (`on`, `off`, `inconclusive` or `unmeasured`) and the source (`project <file>`, `release` or `-`). For each name, it reads the newest result file of `<[evals] dir>/results` that holds a verdict of that name. Then it reads the table of the release that the binary holds.

It starts no agent and needs no `[evals]` table. With `--json`, it prints `{"verdicts":[{"name","verdict","source","file"}]}`. Exit code 0, or 3 for a configuration error.

`eval verdict --release` prints the table of the release instead. It has one line for each name that has a row. The line gives the verdict, the rule, and the runs and passes of each arm. It also gives the costs, the 2 intervals, the batch and the version of Claude Code. With `--json`, it prints `{"release":[...]}`. It reads the binary only, and it needs no project. [evals.md](evals.md#the-records-of-a-release) gives the form.

`eval verdict --compare <treatment>,<control> <result file>...` gives the verdict of 2 arms of 1 or more results of `eval run --arms`, on the complete waves. It uses the bootstrap, the rules and the floor of the verdict of a skill. It joins the files by the eval and the number of the run ([evals.md](evals.md#--arms)). It prints both intervals and the number of waves, and with `--json` the item `{"treatment","control","waves","planned_waves","evals","pairs","with","without","difference","cost_ratio","verdict","rule","below_floor"}`. It needs no project.

A verdict needs 5 evals and 15 complete pairs. Below that, it is `inconclusive` with `"below_floor": true`, and the item of `eval verdict --json` and of `--ab` has the same key.

The exit codes are:

- 0;
- 2 for names that are not 2 different arms of the files, a missing file argument, or `--release`;
- 3 for a file that cannot be read or that is no result of `--arms`. It is also 3 for a run of one eval in one arm that 2 files hold. A file that names an arm, an eval or a run twice, or has a negative cost, is no result of `--arms`.

### eval records

`eval records <result file>` reads one result file of `eval run --ab` or `eval run --arms`, and prints one record for each run of each arm, as JSON Lines on stdout. A record has the 9 keys `skill`, `eval`, `run`, `arm`, `pass`, `cost`, `tokens`, `models` and `claude_code`, and no other key. A result of 0.8.0 gives 3 more keys after them: `harness`, `turns` and `seconds`. The command builds each record from these values (12 for a result of 0.8.0). Thus no path and no text of the file reaches the output.

It computes each item again from its records, and it compares the result with the item of the file. It prints the number of records on stderr. It takes one file and no option. [evals.md](evals.md#the-records-of-a-release) gives the form of a record. The exit codes are:

- 0;
- 2 for a usage error;
- 3 for a file that is not a result of `--ab` or `--arms`, or an item with no verdict. Also 3 for a value outside its form or a result that the records do not repeat.

## transcript

```text
spec-dna transcript <file or dir>... [--expect <id>]... [--format <name>]
spec-dna transcript <file or dir>... --cost [--change <slug>] [--prices <file>] [--format <name>]
```

`transcript` reads agent transcripts. The format comes from an adapter. The adapter `claude-code` reads Claude Code JSONL. For each session and episode, it reports these counts:

- the input, cache-creation, cache-read and output tokens;
- the tool calls;
- the documents and sections that the agent read.

It prints counts and ids only. It never prints the text of a prompt, a command or a file. [transcript.md](transcript.md) gives the details.

With `--cost`, the command prints the list price of the transcripts in USD, by change, model and role, in place of the report. It also reports the advisor calls by the class of the change. A session that no rule ties to a change is `unassigned`. It does not take `--expect`. [transcript.md](transcript.md) gives the rules, the count, the price table, the output and the limits. The rules, in order, are these:

1. the option `--change`;
2. the change that the session names;
3. the branch;
4. the paths that the session edits against the `Files` of the started changes;
5. the change of the episode before;
6. the record of a change that has the session in an acceptor entry or a follow-up entry.

| Option | Effect |
| --- | --- |
| `--cost` | Print the cost report. `--json` gives it as one JSON object |
| `--change <slug>` | Put each session on this change, before each other rule. It needs `--cost`. `unassigned` is no name of a change |
| `--prices <file>` | Read a TOML file of prices. Each of its rows replaces the row of that model in the price table of the release. It needs `--cost` |

| Code | Meaning |
| --- | --- |
| 0 | The command printed a report |
| 2 | Usage error: no file, a file that is absent or that no adapter reads, or an unknown `--format`. Also `--change` or `--prices` with no `--cost`, or `--expect` with `--cost`. Also a `--change` that is not a name of a change (one folder name, with no space and no leading `.`). Also a prices file that is absent or not valid |
| 4 | A git or file system error |
| 5 | `--change` names no change folder, no archive file under `.spec-dna/accepted/` and no change that `spec-dna log` lists. With no `spec-dna.toml` that the command can read, no slug names a change |

## hook

```text
spec-dna hook context-meter [--levels <a,b,...>] [--subagent <n>]
spec-dna hook fanout-cap [--cap <n>]
spec-dna hook protect-tests [--mode <fix-branches|always>] [--test <glob>]...
spec-dna hook protect-approvals [--intent <dir>]...
spec-dna hook subagent-card [--state <line>]... [--agent <name>]...
spec-dna hook return-state [--state <line>]... [--agent <name>]...
spec-dna hook fix-limit [--limit <n>] [--intent <dir>]... [--blocked <line>]
```

The hooks use the event names of Claude Code, so they belong to its adapter ([agents.md](agents.md)). A coding agent runs `hook`. The agent starts it on an event, such as a tool call or the start of a subagent. It sends one JSON object on stdin. spec-dna reads at most 1 MiB of it.

A hook never reads `spec-dna.toml`, never checks the pin and never scans the repository. It reads at most one more file. `protect-tests` reads no file, and runs `git` at most 2 times, only for a path that matches a test glob. `protect-approvals` runs `git` only for a command whose `git` has the subcommand `commit`. It then runs `git` 3 times, and 2 more times for each artifact file that the working tree changes.

A hook ignores unknown flags and bad values. The exit code is always 0. An error gives no output. A hook prints JSON only when the agent must see a message.

`context-meter` runs after a tool call (the `PostToolUse` event of Claude Code). It finds the size of the context in the transcript of the agent. The size is the input, cache-creation and cache-read tokens of the last entry of type `message` in `usage.iterations` of the last assistant message. When no such entry has them, the hook uses the `usage` of that message.

The hook skips a line of the model `<synthetic>`. The hook reads the file from its end, 256 KiB at a time, up to 4 MiB. When the size reaches a level of `--levels`, the hook tells the agent once, with `additionalContext`.

In a subagent, the transcript is `<directory of transcript_path>/<session_id>/subagents/agent-<agent_id>.jsonl`, and `--subagent` gives the only level. A level of 0 or an empty list disables the meter. The `session_id` and the `agent_id` must have 1 to 64 characters of `A-Za-z0-9_-`.

The hook keeps one empty file for each level that the context reached, in `<temporary directory>/spec-dna-meter/`. When the size falls below 2/3 of the first level (the agent compacted its context), the hook removes the files of the session. Then the hook can report the levels again. The hook also removes files that are older than 3 days.

`fanout-cap` runs before a `Workflow` tool call (the `PreToolUse` event). It reads the script of the workflow from the first of these sources that exists:

1. `tool_input.script`.
2. The file `tool_input.scriptPath`, in the `cwd`.
3. `.claude/workflows/<name>.js` or `.mjs`, in `$CLAUDE_PROJECT_DIR`.

The hook finds an upper limit of the `agent(` calls: the call sites, multiplied by the sizes of the loops around them. The hook recognizes the loops `map`, `filter`, `forEach` and the other array methods, `for`, `while`, `do`, `pipeline` and `Array.from`. It recognizes a list that is a literal, a variable with a literal, `.slice` with numbers, and `Array.from({ length: N })`. Any other list has no limit.

A named function counts once for each mention of its name. A call of itself and a `workflow(` call have no limit. The hook allows a script that it cannot read (for example, when its brackets do not match).

When the limit is above the cap, or if there is no limit, the hook answers `permissionDecision: "ask"`, and the user decides. The cap is `SPEC_DNA_FANOUT_CAP` if it is set. Otherwise the cap is `--cap`, and its default is 10. A cap of 0 disables the hook.

`protect-tests` runs before an `Edit` or `Write` tool call (the `PreToolUse` event). It asks the person before an edit of a test file that git tracks. It reads `tool_name`, `tool_input.file_path` and `cwd` of the event, and `CLAUDE_PROJECT_DIR` of the environment. The hook does not see an edit through a `Bash` call.

`init` writes the command from `[harness] protect-tests` and `[evidence] tests`, with one `--test <glob>` for each glob ([`[harness] protect-tests`](config.md#parts)). The generated command ends with `2>/dev/null || true`, so an error gives no output and the edit continues. An empty `[evidence] tests` list writes no hook.

`--mode` is `fix-branches` or `always`. An absent or unknown value has the same effect as `fix-branches`. With no `--test`, the hook prints nothing. The steps, in this order:

1. The tool is `Edit` or `Write`.
2. The root is `CLAUDE_PROJECT_DIR`, else `cwd`. `file_path` is absolute and below the root. If it is not, the hook resolves the links of the root and of the folder of the file, and tries again. A path with a `..`, `.` or empty segment stops the hook.
3. The path relative to the root matches a `--test` glob. With no match, the hook stops, and no process starts.
4. For `fix-branches`: `git symbolic-ref --short -q HEAD` gives a name that starts with `fix/`. A detached HEAD stops the hook.
5. `git ls-files --error-unmatch` finds the file in the index. A new file stops the hook.
6. The hook answers `permissionDecision: "ask"` with a reason. The reason has the relative path and, for `fix-branches`, the branch.

Each step that fails gives no output. `git` runs with `GIT_OPTIONAL_LOCKS=0`. The hook stores nothing. A run with `claude -p` cannot ask the person. The agent of the Claude Code adapter then denies the edit, and the model reads the reason.

`protect-approvals` runs before a `Bash` tool call (the `PreToolUse` event). It denies a call of an agent that approves a document. It reads `tool_name`, `tool_input.command`, `cwd` and `agent_type` of the event, and `CLAUDE_PROJECT_DIR` of the environment.

`init` writes the command when `[harness] protect-approvals` is `true` ([`[harness] protect-approvals`](config.md#the-table-harness)). The command has one `--intent <dir>` for each folder of the `intent` layer from the repository root, for example `docs/intent`. The generated command ends with `2>/dev/null || true`. The hook never reads `spec-dna.toml`.

The hook joins a line that ends with a backslash to the next line. It splits the command into segments at `;`, `&`, `|`, brackets, backticks and line feeds, and each segment into words at white space. It removes the quotes, so `sh -c "..."` gives its inner words. This is a text scan, not a shell parser. The rules, in this order:

1. A segment with a word whose last path part is `spec-dna` and a later word `approve`: deny.
2. A segment with the word `git` and its subcommand `commit`, where a word before the word `git` in the call has `accepted` or `approved`: deny. The reason says to run the edit and the commit as 2 calls. The test ignores the path `.spec-dna/accepted/`. This is for an edit and a commit in one call. With no `--intent`, the hook skips this rule, rule 3 and rule 5.
3. A segment with the word `git` and its subcommand `commit`: the hook reads the repository. The options of `git`, such as `-C <dir>`, can come before the subcommand. The folder is `cwd`, else `CLAUDE_PROJECT_DIR`. A `cd <dir>` segment before the commit, and `git -C <dir>`, move it. The hook expands `~`, `$PWD` and `$CLAUDE_PROJECT_DIR` (also with braces) at the start of a dir. For another dir with `$` or `~`, the hook inspects the repository of `cwd` and of `CLAUDE_PROJECT_DIR` too.

    The old tree is `HEAD`, or `HEAD~1` with `--amend`. A tree that is not there is the empty tree. The candidates are the artifact files `<dir>/<slug>/intent.md`, `spec.md` and `plan.md` that the working tree changes against the old tree (`git diff --name-only`), and the untracked ones. For each candidate, the hook compares the old status with the status in the index and in the working tree. It denies the call if a new status is the approval value, and the old status is not.

4. In the same repository check as rule 3, the candidates also include the record `<dir>/<slug>/acceptance.toml`. The hook reads `acknowledged-by` in the old tree, in the index and in the working tree. It denies the call if the index or the working tree has an entry that the old tree does not have. The reason tells the agent to remove the entry. Only a person acknowledges a record.

    The candidates also include the archive files under `.spec-dna/accepted/`. The hook denies a new archive file whose content is not that of a record that the same commit deletes from a change folder. It also denies a change of an archive file that the old tree has (a delete passes). So the commit of `finish` passes, because it deletes the record and adds the same content.

5. Rule D. The hook denies the call when both of these conditions are true:
    - the event has `agent_type` `acceptor` (a subagent of that name, or a session that starts with `claude --agent acceptor`);
    - a segment has `git commit` that commits more than the record `acceptance.toml` of a change.

    The rule runs before rule 3. It reads the text of the command and the index. It cannot enforce a limit on a write of a file ([harness.md](harness.md#spec-dna-hook-protect-approvals) gives the cases and the limits).

A deny is `permissionDecision: "deny"` with a reason. The reason of rule 3 names the path and the status. It tells the agent to restore the status. It also tells the agent to ask the person to run `spec-dna approve <slug> <artifact>` in a terminal of their own. Bad JSON, no git, a git error and a path that the hook cannot read give no output. [harness.md](harness.md#spec-dna-hook-protect-approvals) gives the limits.

`subagent-card` runs when a subagent starts (the `SubagentStart` event). With a non-empty `agent_type`, it prints `hookSpecificOutput` with `hookEventName` `SubagentStart` and the [card](harness.md#spec-dna-hook-subagent-card) as `additionalContext`. The agent `acceptor` gets another line 3. With an empty or absent `agent_type`, bad JSON or another event, it prints nothing. It reads no file. Its flags are in the table below.

`return-state` runs when a subagent stops (the `SubagentStop` event). It reads `hook_event_name`, `agent_type`, `agent_transcript_path`, `last_assistant_message` and `stop_hook_active`.

The report is the `message` of the last call of the tool `SubagentHandback` in the transcript. With no such call, it is `last_assistant_message`. If an assistant text follows that call in the transcript, a state line at the end of `last_assistant_message` also passes. The reason is that such text is a later report. The hook reads the transcript from its end, 4 MiB at most.

If the last line of the report is no [state line](harness.md#spec-dna-hook-return-state), it prints `{"decision":"block","reason":"<reason>"}`. It prints this only when `stop_hook_active` is the boolean `false`. With a state line, an empty `agent_type`, no report or bad input, it prints nothing. It stores nothing. Its flags are in the table below.

`subagent-card` and `return-state` take these flags. `init` writes them into the command, because a hook reads no `spec-dna.toml`. They need 0.8.2 or later: a hook of 0.8.1 ignores them, so it uses the 4 lines of 0.8.1 and acts for each agent. With no flag, each hook acts as in 0.8.1. A value that does not fit gives the default, and the hook never fails.

| Flag | Meaning |
| --- | --- |
| `--state <line>` | One of the 4 [return states](harness.md#return-states), in the order complete, complete with concerns, needs context, blocked. Give it 4 times, as `--state=<line>`. One `--state=''` turns the states off: the card has no line 6, and `return-state` never blocks. Any other number of `--state` flags gives the 4 lines of 0.8.1 |
| `--agent <name>` | An `agent_type` that gets the card and the check of `return-state`. The flag can repeat. With no `--agent`, each agent gets them |

`fix-limit` runs after a call of `Bash`, `Edit` or `Write` (the events `PostToolUse` and `PostToolUseFailure`). It counts the [failed fixes](harness.md#spec-dna-hook-fix-limit) of one shell command for each agent.

| Flag | Meaning |
| --- | --- |
| `--limit <n>` | The number of failed fixes at which the hook speaks. `0`, or no `--limit`, turns the hook off |
| `--intent <dir>` | A folder from the root of the project. An edit below it is no fix. The root is `CLAUDE_PROJECT_DIR`, else the `cwd` of the event. A relative `file_path` starts at the `cwd` of the event. For a `file_path` with `.` or `..`, the system resolves the folder of the file, also through a link. Another `file_path` below the root is compared as text, so the hook does not follow a link in it. A path that the hook cannot resolve is below no folder. `init` writes one flag for each folder of the layer `intent` |
| `--blocked <line>` | The line of the state "blocked", for the last sentence of the message. An empty value drops that sentence. With no `--blocked`, the line is `State: BLOCKED` |

| Event | Tool | What the hook does |
| --- | --- | --- |
| `PostToolUseFailure` | `Bash` | The first failure of a command makes a count of 0. A later failure adds 1 if the agent has an edit mark. Each failure removes the mark. When the count reaches the limit, the hook prints the message as `additionalContext` of `PostToolUseFailure`. It prints it once for each key, also for failures that run at the same time. A pass at the same time has [limits](harness.md#spec-dna-hook-fix-limit) |
| `PostToolUse` | `Bash` | Deletes the count of the command, and then the file of its message |
| `PostToolUse` | `Edit` or `Write` | Sets the edit mark of the agent, except for a `file_path` below an `--intent` folder |

When `is_interrupt` of a `PostToolUseFailure` input is the boolean `true`, the hook reads and writes no state, and it prints nothing.

The key of a count has 3 parts. They are the session id, the agent (`main`, else `agent_id`) and a hash. The hash is the first 8 bytes of SHA-256 of the session id, a zero byte and the command, in hexadecimal. In the command, each run of white space counts as one space. The hook removes no space at the start or the end. The `session_id` and the `agent_id` must have 1 to 64 characters of `A-Za-z0-9_-`.

The state is one file for each count, one for each mark and one for each message, in `<temporary directory>/spec-dna-fix/`. A count file holds a number, and the other files are empty. A call prints the message only if it can create the file of the message and then still finds the count. If a pass removed the count, the call removes the file that it made. No file holds text of a command. The hook removes a file that is older than 3 days.

It uses the folder only if it is a folder, and no symlink, that your user owns. To test the owner, it makes an empty file in a real folder and removes it. In a folder that it does not use, it keeps no state, it changes no other file, and it prints nothing. No write follows a symlink, and the hook replaces a count file in one step.

## upgrade

```text
spec-dna upgrade [--dry-run] [--layout [--areas <file>]] [--pin-file <file>]
```

`upgrade` moves a project that pins spec-dna 0.4.0 or later to the version of the binary that you run. It is also the command that moves the pin. It has no `--to` option, because the binary embeds the standard of its own version. A project with an older pin first moves to 0.4.2 and then runs `upgrade`. [The upgrade guide](guides/upgrade-0.5.md) gives the procedure for 0.5, and [the guide for 0.6](guides/upgrade-0.6.md) the procedure for 0.6.

| Option | Meaning |
| --- | --- |
| `--dry-run` | Print the diff of each file and write nothing. It needs a clean tree, as a write does |
| `--layout` | In a mixed root, also move the folders of the other 0.5 namespaces into the 0.6 folders. Also move the documents that have the name of a top file to the top file of their root |
| `--areas <file>` | With `--layout` only. A TOML file with the table `[areas]`. Each key is a document id of the 0.5 tree, and each value is an area: `"specs/pumps" = "pumps"`. Each mapped document moves to `<root>/requirements/<area>/<slug>.md`. Save the file outside the repository, as the file of `--pin-file`. A 0.6 project gets exit code 2 |
| `--pin-file <file>` | The file `spec-dna-pin.toml` of the release, as a path from the current folder. `upgrade` copies its sums into `[spec-dna-sha256]`. The binary cannot know its own checksum |

Save the file of `--pin-file` outside the repository, for example in the folder above it: `--pin-file ../spec-dna-pin.toml`. A file inside the repository makes the tree not clean, so `upgrade` refuses it (exit code 1). Verify the file with `gh attestation verify`. The command prints nothing when its output goes to a file or a pipe, so check its exit code (0 means verified).

`upgrade` always reads and checks this file. The key `spec-dna` must be the version of the binary, and `[spec-dna-sha256]` must have valid sums. If not, `upgrade` exits with code 3. A project that has `[spec-dna-sha256]` needs the flag when the pin changes. A project with no table gets the table from the file, and the report says so.

`upgrade` reads the committed tree (`HEAD`), and it starts only from a clean tree. A staged change, an unstaged change and an untracked file that git does not ignore give exit code 1. A tracked file with the git flag `assume-unchanged` or `skip-worktree` counts when its text on disk is not the committed text, because `git status` does not list such an edit. The message gives the count and the first 5 paths. It also tells how to keep the work: stash the changes with `git stash -u`, run `spec-dna upgrade`, commit its paths, then run `git stash pop`. A repository with no commit also gives exit code 1. `--dry-run` has the same rules.

`upgrade` computes the whole plan in memory, runs the proof, and writes nothing before the proof passes. It does these 7 steps and stops at the first failure:

| Step | What it does |
| --- | --- |
| 1. Check | Refuses a tree that is not clean. Reads the old configuration. Builds the whole plan in memory |
| 2. Configuration | Renames the old names: the types (`change` gives the 3 types `intent`, `spec` and `plan`), the statuses, the keys of `[budgets.*]` and the role `reviewer`. Removes `spec-writer`. Writes `[change] policy = "none"` and the layers that the types in use need, with no limits. Sets the pin to the new version, with the sums of `--pin-file`. Keeps each comment and each line ending. Writes the keys below |
| 3. Front matter | Rewrites each `type:` and each `status:` that changed. A `proposed` or `accepted` change becomes an `intent` that is `draft` or `accepted`, and a `rejected` change becomes a `closed` intent. A `done` change and a former `note` become `research`. `upgrade` writes `was-type` (`change` or `note`) on each such document, and it adds a front matter if the document has none. It removes the `status` line of a `done` change |
| 4. Harness | If `[harness]` exists, makes these edits. Renames the role keys. Renames the skills of 0.6 in `skills` (`intent` is `brainstorm`, `spec` is `specify` and `clarify`, `plan` is `write-plan`, [harness.md](harness.md#upgrade-from-06)). Omits a new name that is off by default, and names it in the report. Adds to a list that is not empty each skill that is new in 0.7.0 and that `init` proposes for the profile and the level. The report names each one added ([profiles.md](profiles.md#what-init-writes-for-each-profile)). Writes the new parts as off: `skills = []`, `review-md = false` and `protect-tests = "off"`. A project at level `full` gets `code-simplifier = { claude-code = "none" }` in `[harness.roles]`. Deletes an unedited generated file under its old name. Keeps an edited file, and `check` reports it (SD501). Never replaces a file that has no marker. For a 0.5 project, it disables that role |
| 5. Changes and layout | Always: moves each `proposed`, `accepted` or `rejected` change with `git mv` to `<root>/intent/<slug>/intent.md`, in its own root. Writes its old id into `aliases`. The slug is the file stem, or the folder of an `index.md` or a `README.md`. With `--layout` only: moves the 6 folders of a mixed root that the next paragraph lists. Writes the old ids into `aliases`. A `done` change and a 0.5 spec stay where they are, because only a person can choose the area of a spec. `--areas` gives the choice. The top files and the areas are in the paragraphs below |
| 6. Proof | Checks the items below. If the proof fails, `upgrade` writes nothing and exits with code 1 |
| 7. Report | Lists the proposals to delete and the decisions to check. Lists the files that it kept, the links that it did not rewrite and the changes of behavior |

In step 2, `upgrade` also writes the keys that keep a 0.5 document as it was:

- `required-sections = { intent = [] }` in each mixed root with a migrated change;
- `[budgets.intent]` of 10,000 and 20,000, if a migrated change is over 12,000 characters;
- `live-sections = { decision = [] }` in each root that has no `live-sections` and can hold a decision. Thus no 0.5 decision gets a live section by default.

If the 0.5 key `types` has `change`, the new list has `intent`, `spec` and `plan` at its place. The reason is that the intent layer holds the 3 types together. A list of many lines that needs this change is a hand edit (exit code 3). The reason is that the plan keeps the comments of such a list only if its length stays.

A 0.6 project gets 2 more edits of `spec-dna.toml` beyond the pin. Both add values only, both follow an exact rule, and the report names each of them:

- The file has the key `types`, `[change] policy` is not `none`, and the list lacks `intent`, `spec` or `plan`. `upgrade` adds the absent types. With the policy `none`, no command writes a `spec` or a `plan`, so the list stays as it is. An empty list (`types = []`) means that every type is valid, so it also stays as it is.
- `linked-from` of `[layers.pending]` is exactly `["intent"]`, the value that `init` 0.6.0 wrote. `upgrade` adds `requirements` and `decisions`, for each of them that the graph has. Another value stays.

These edits change `spec-dna.toml`. A new `types` list also changes the generated skill, because the skill lists the types of the project. SD503 does not count the skill, so the pull request of the pin can hold these edits. If a list has many lines, `upgrade` does not edit it. It prints a warning that names the hand edit.

`--layout` moves the folders `contracts`, `invariants`, `guides`, `runbooks`, `reference` and `notes` of a mixed root. They go to `interfaces`, `rules`, `procedures`, `procedures`, `research` and `research`, with each tracked file under them. A root of one type keeps its path.

Also with `--layout`, a document of a mixed root becomes the top file of the root when its file stem is in this table. The stem is lowercase, and `_` is read as `-`:

| File stem | Top file |
| --- | --- |
| `roadmap` | `roadmap.md` |
| `product-overview`, `overview` | `product.md` |
| `open-questions`, `questions` | `questions.md` |
| `glossary`, `terms` | `terms.md` |
| `architecture`, `system` | `system.md` |

A document qualifies only if all these are true:

- Its 0.5 type is `note`, `reference`, or a `change` that is not `done`. A `change` named `roadmap` becomes the top file, not an intent.
- It has no requirement: no item with a legacy key, and no item with a slug key and a BCP 14 word.
- It is directly in the root, or directly in `notes/`, `reference/` or `changes/`.
- Its size is not above the hard budget of the type of the top file. A `note` or a `reference` has no hard budget, and the types `product`, `system`, `terms`, `roadmap` and `questions` have one. A document over it would give SD702.

The moved file has no `type` line, no `status` line and no `was-type` line, because its place gives the type. Its old id is an alias, the key `types` (if the project has it) gets the type. The graph gets the layer `foundation` or `pending`. A document is no top file in these cases:

- 2 documents want the same top file;
- the top file exists;
- the id of the top file is the id or an alias of another document (also in another root);
- the id of the document names more than one document already;
- a document is over the budget.

The report has one `kept` line that names the paths. Each such document follows the other rules of `upgrade`: a change moves to the intent layer, and `--layout` renames its folder. The upgrade does not stop. A 0.6 project gets no move to a top file, because SD503 forbids a move of a document in the pull request of the pin. For a 0.6 project, see [After the upgrade: top files and areas](guides/upgrade-0.5.md#after-the-upgrade-top-files-and-areas).

`--areas <file>` moves the documents that the file maps. The file has one table, `[areas]`, and each entry is `"<id of the document in the 0.5 tree>" = "<area>"`. A mapped document goes to `<root>/<folder of the requirements layer>/<area>/<slug>.md` in its own root, with its old id as an alias. The plan adds each area to the key `areas`, sorted, and writes the key if the file has none.

These cases stop the plan (exit code 1), and nothing is written:

- an unknown id;
- a document that is not a `requirements` document in 0.6;
- an area that is not one folder name (letters, digits, `-` and `_`);
- 2 areas that differ only in case;
- a target that exists;
- 2 documents with one target.

A file that does not parse, that has no table `[areas]` or that has a value that is not a string is exit code 3. `--areas` without `--layout` is exit code 2. A 0.6 project with `--areas` is exit code 2: `` `--areas` moves documents of a 0.5 project; in a 0.6 project, run `spec-dna mv` in a pull request of its own ``.

After the moves, `upgrade` removes each folder that a move left empty, from the deepest folder to the highest. A folder with any file stays, also an ignored file, and the root folder of the document stays. Git does not track folders, so the output does not list them. `--dry-run` removes no folder.

The plan compares the paths of a target in ASCII lowercase, because some file systems fold the case of a name (macOS, Windows). Thus `docs/Roadmap.md` and `docs/roadmap.md` are one target on each file system. A top file that exists under another case keeps the document. 2 files with targets that differ only in case are 2 files with one target.

A stop of step 5 is exit code 1, and the message names each path. These are the causes:

- a slug that is not valid;
- 2 moves with one target;
- a target that exists;
- a target in another root;
- an `exclude` glob that matches a moved path;
- each cause of `--areas` above.

A configuration with no `[harness]` table, or with the level `none`, gets no harness file. `upgrade` writes the 0.6 adapters, as `init` does. With the table `[system]`, the adapter skill gets the paragraph about the LikeC4 model ([agents.md](agents.md#instruction-files)), and a second run changes nothing. `upgrade` never adds the model folder to `[change] watch-paths`: `init --reconfigure` does. It changes a document body only for the link destinations of a move. It never renames the file stem of a decision, so `legacy-ids` patterns still resolve. The one change of a stem is the move of a change into `intent/<slug>/intent.md`.

When 2 old types with explicit keys merge into one, `upgrade` keeps the weaker value. `upgrade` never commits and never deletes a document. A second run after the commit changes nothing and prints `spec-dna upgrade: nothing to change`, then the note on the test gates where it applies (below). A second run before the commit gives exit code 1.

The proof reuses the preservation check of `mv`. It checks these items:

- Each id, alias, legacy id, section anchor and requirement key of the old tree resolves to the same object in the new tree.
- The hash of each requirement and each section is the same. The locked hash of each decision is the same too.
- Each link of a document goes to the same file as before.
- Each document has the 0.6 type that the mapping gives. A document that became a top file has the type of the top file.
- The new configuration parses, and the layer graph has no cycle.
- No error of the rule groups `references` (SD101, SD102, SD104, SD106) and `ids` (SD201 to SD205) is new.

A pointer of `[conventions]` that names a document by its path is not edited. With `--layout`, such a pointer breaks (SD106), and the proof fails. Write the pointer as the id of the document, commit the change, and run `upgrade` again.

The text output has one line for each file: `moved <from> -> <to>`, `wrote <path>`, `removed <path>` or `kept <path>: <reason>`. With `--dry-run`, the verbs are `would move`, `would write` and `would remove`, and the diff of the file follows each line. Then come the proof line, the report and the `git add` command that stages the result:

```text
to commit: git add -A -- :/spec-dna.toml :/docs/intent/dose-limit/intent.md
```

The paths start with `:/`, so the command works from each folder. The command lists the new path of a move and not the old path, because `git mv` has already staged the rename.

One `next:` line follows the command. SD503 does not count `spec-dna.toml` when only these items change to a later version ([diagnostics.md](diagnostics.md#files-that-sd503-counts)):

- its pin;
- its table `[spec-dna-sha256]`;
- the new skill names in the list `skills`;
- the lines `return-states = []` and `card-agents = ["spec-dna"]` of `[harness]`.

In that case the line says that the commit can also hold other work. The file `spec-dna.toml` can have other edits, or the project can be at 0.5 or earlier. Then the line says that the commit goes in a pull request of its own. A plan that leaves `spec-dna.toml` as it is has no `next:` line.

The advisor role ended in 0.11.0 ([ADR 0062](adr/0062-the-advisor-role-leaves-the-product.md)). The plan writes each generated file again without its advisor text. It removes `.claude/agents/fallback-advisor.md` when its marker shows no hand edit, and it keeps an edited file, and a file with no marker, with a `kept` line. It removes `advisorModel` from `.claude/settings.json` when the value is the one that 0.10.4 wrote, and it keeps another value with a `kept` line ([harness.md](harness.md#generated-files)). At the level `none`, it removes none of these. It leaves `spec-dna.toml` as it is, so the warning SD508 stays until you remove the entry `advisor`. Run `upgrade` before you remove it ([diagnostics.md](diagnostics.md#adapters-harness-configuration-and-evals-sd501-to-sd508)). A second run changes none of these files. The project can run the pre-commit hook `typos` with no setting for the hashes of the markers and of the acceptance records. Then a `note:` line follows ([init.md](init.md#spell-checkers)).

`upgrade` can print 5 more `note:` lines. Each reads the committed tree (`HEAD`), and `upgrade` edits no file for them. A second run prints only the fourth, because its plan is empty. The fourth note has no such limit.

- The first note names the files that `upgrade` does not write and that still name the old version. The old version is the old pin, and a tag such as `v0.7.1` counts too. The search reads the number and not the name of a tool. Thus the note says that a match can be the version of another tool with the same number.

  The search reads the files that git tracks in `HEAD`. It looks for a whole version number: `0.7.1` is not in `10.7.1`, `0.7.10`, `0.7.1.2` or `0.7.1x`. It skips these files:
  - a binary file;
  - a file that `upgrade` writes, removes or moves, and a file that it keeps (it has its own `kept` line);
  - a lock file: a name that ends with `.lock`, `-lock.json`, `-lock.yaml` or `-lock.yml`, and `go.sum`;
  - a changelog: a name whose part before the first dot is `changelog`, `changes`, `history` or `news`, in any case;
  - each file below `.spec-dna/`.

  These files name other versions by design. The note names at most 20 paths, in the order of the paths, then the count of the others. The list is a list of candidates: a file can name the version in prose. A pre-release id (`0.7.1-rc1`, `0.7.1+b`) counts as the version, and so does a file name such as `docs/changelog/0.7.1.md`. A pin that is not a version number (it needs 2 dots) gives no note.
- The second note names the acceptance records that the commit of `upgrade` does not make stale. It reads `<folder of the intent layer>/<slug>/acceptance.toml` of each open change. A record is stale (SD929) when the hash of the code paths that it lists changes. It is also stale when a changed code path is in its scope and not in its list.

  The configuration, the adapters, the harness files, the hook files and the starter files of the evals are tool files. A tool file is no code path. The default `tree-exclude` also leaves out the Markdown files. Thus a normal upgrade makes no record stale, and the note says so.

  `upgrade` can change a code path that a record lists or that its scope matches. Then the note names the record and the path. It also asks to accept the change again after the commit. The note does not read the state of a record before the commit: a record that is stale now stays stale, and `check` reports it.

  A record in `.spec-dna/accepted/` belongs to a finished change, and no check reads it again, so the note leaves it out. A record that does not read (a file that is not valid TOML, or that has an unknown key) is not in the note. The note says how many records it could not read, in one clause, and `check` reports them. A project with no open record gets no note.
- The third note is for a project that pins a release before 0.8.2 and sets `[evidence] reports`. It says that a failed bound test case now gives the error SD624 in place of the warning SD616 in `standard` and `strict`. It also names the rules that lower this severity (`reports = "warning"` or `SD624 = "warning"` in `[rules]`).
- The fourth note is for a project of `standard` or `strict` with a policy other than `none`. It names the test gates and the rule files that no glob of `[change] watch-paths` or `high-risk-paths` matches.

  The files are the list that `init` detects ([init.md](init.md#questions)). The list has runner configurations, `AGENTS.md`, `CLAUDE.md` and `GEMINI.md`, also in folders. It also has a glob for each rule folder of an agent tool, such as `.cursor/rules/**`. The note reads such a glob as a path, so a glob of the configuration matches it only when it matches this text.

  The list takes some files because of their name. These are a runner file, a file with the prefix of a gate, or a rule file of an agent. For such a file, the note proposes `**/<file name>`. For `.config/nextest.toml`, it proposes `**/.config/nextest.toml`. Thus the glob also matches such a file in a new folder. A path that the list takes because of its full path, and a rule folder, show as they are.

  Each proposed text shows once. The note shows at most 8 texts, then `and <n> more` for the other texts. The count at the start of the note counts the files. A proposed glob also matches a file in a vendored or fixture folder. Edit the glob if such a file must not count.

  The note ends with the advice to list them in `watch-paths`, to get a proposal for a change that edits them. For one file, the note reads `1 file of test gates and rules matches no glob`, and it says `list it`. A project of `lite`, and a project with no such file, get no note. `upgrade` adds no key. The note shows at each run, also when the plan is empty, until a glob matches each file.
- The fifth note shows when both of these conditions are true:
  - the configuration that `upgrade` leaves has an absent or empty `[evidence] reports`;
  - a tracked file calls `evidence run` or `evidence stamp`.

  It names each such file: ``note: `[evidence] reports` is empty, and these files call `evidence run` or `evidence stamp`: <files>; `evidence run` runs its program and stamps nothing, and `evidence stamp` exits with code 3 (docs/guides/change.md#turn-the-reports-on-in-2-pull-requests)``. A call is a line with the words `evidence` and `run`, or `evidence` and `stamp`, with only spaces or tabs between them. A letter, a digit, `-` and `_` are parts of a word. A line whose first text is `#` or `//` is a comment and does not count.

  Markdown files, `spec-dna.toml` and the files below `.spec-dna/` do not count. The search reads words, not a parsed command, so read each file that the note names. With an empty plan, the note does not show.

`upgrade` also prints one `note:` line for each document of a `forever` layer that has `was-type` and whose type is not `research`. It does so for a project that pins a release before 0.9.3. The note names the path, and says that from 0.9.3 SD202 reports the deletion of the document. It says to keep the document and end it in the way of its type, or to move it with `spec-dna mv`. A project with no such document gets no note.

The report lists these items:

- each `done` or `rejected` change that no document references, as a proposal to delete;
- each decision with no `status` in its front matter. spec-dna does not read a `Status` section;
- each locked decision that cites a migrated change, because `finish` does not stop on a reference in locked text;
- each kept harness file, each `kept` line of a top file, and each ended role with its model;
- the first 5 links of each kind that `upgrade` did not rewrite (see the limits below);
- each edit of `spec-dna.toml` beyond the pin (the `types` list and the `pending` layer of a 0.6 project);
- the table `[spec-dna-sha256]`, if `--pin-file` added it, each warning of the harness configuration and each hand edit of `spec-dna.toml` that the plan cannot make;
- a note for a project that pins a release before 0.8.2 and sets `[evidence] reports`. The note says that a failed bound test case now gives the error SD624 in place of the warning SD616 in `standard` and `strict`. It names the rule that lowers this severity: `reports = "warning"` (the group) or `SD624 = "warning"` in `[rules]`. A project with no key `reports` gets no note;
- the notes on `was-type` (above), for a project that pins a release before 0.9.3;
- a note for a project of `standard` or `strict` with test gates or rule files that no glob of `watch-paths` or `high-risk-paths` matches. It adds no key;
- a note for a project of `standard` or `strict` that has a `[harness]` table and no key `agents-skills`. It shows when the plan of `upgrade` is not empty. It adds no key ([init.md](init.md#upgrade));
- the note on the files that call `evidence` while `[evidence] reports` is empty (the fifth note above), when the plan of `upgrade` is not empty;
- the changes of behavior in the list below, for a project of 0.5 or earlier only;
- the count of each error code of `check --all` on the new tree, without SD506. The check uses the new tree as its own base, as `check --all` does after the commit of the upgrade. Thus an old excess of a budget (SD702) is not an error, and an advisor entry that the tree already had gives no SD508 here, also when a rule makes SD508 an error. `check --all` on the same tree reports that SD508. The check of a pull request compares with the merge base, so it can report other new findings.

For a project of 0.5 or earlier, `upgrade` reports these changes of behavior, and the [release page of 0.6.0](releases/0.6.0.md) records them. The report of a 0.6 project does not list them. The field `behavior` of `--json` is the same for each source:

- A former `note` is now `research`, with `keep = "forever"`. SD202 allows the deletion of a `research` document that has `was-type: note` or `was-type: change`, as 0.5 did. This is the only exemption in a `forever` layer.
- `context` listed incidents and notes. It now counts them in one line.
- The context order follows the levels of the graph. `foundation` comes before `rules`.
- The `--json` field `name` of SD405 and SD611 changed.
- 0.6.0 renames types, keys and commands, so it is a minor release that breaks compatibility. Semantic Versioning allows this before 1.0.

With `--json`, the output is one object with these fields:

| Field | Content |
| --- | --- |
| `version`, `from`, `to`, `dry_run` | The version of the binary, the old pin, the new pin and a flag |
| `files` | One entry for each file: `path`, `action` (`write`, `move`, `remove` or `keep`), `note` and `diff`. A `move` entry also has `from`, the old path |
| `proof` | `ok`, `ids`, `requirements`, `sections`, `types` and `failures` |
| `report` | `proposals`, `no_status`, `locked_cites` (`decision` and `change`), `kept`, `ended_roles` (`role` and `model`), `behavior`, `errors` (`code` and `count`), `sums_added`, `outside_links`, `folder_links`, `warnings`, `edits` (the edits of a 0.6 `spec-dna.toml` beyond the pin, as lines of text) and `notes` (the text of each `note:` line of the text output, with no `note:` at the start) |

`outside_links` and `folder_links` are counts. A failed proof gives the object on stdout and exit code 1. A second run gives `files: []`.

| Exit code | Meaning |
| --- | --- |
| 0 | `upgrade` wrote the changes, or nothing needed a change |
| 1 | The tree is not clean, or the repository has no commit. A stop of a move (see step 5). A symbolic link, or a file in the place of a folder, in a path that `upgrade` writes. A path that `upgrade` writes and git ignores. A file that is a document and also an instruction file or a harness file. The proof failed |
| 2 | A usage error, also `--areas` without `--layout` and `--areas` for a 0.6 project |
| 3 | No git repository or no `spec-dna.toml`. A pin before 0.4.0 or after the binary. A file that neither reader accepts. A form that `upgrade` cannot edit (a hand edit). A file that is not UTF-8 and needs an edit. `[spec-dna-sha256]` with no valid `--pin-file`, or a bad `--pin-file` or `--areas` file |
| 4 | A git error, or a write that failed |

A write that fails prints "to restore the tree, run `git reset --hard` and `git clean -fd`". To undo an upgrade before the commit, run these 2 commands. After the merge, a revert needs 2 pull requests, because SD503 of the old binary rejects a configuration and documents together.

If `spec-dna.toml` has a form that `upgrade` cannot edit without a loss of text, `upgrade` exits with code 3 and writes nothing. Two examples are a budget with dotted keys (`guide.soft`) and a `types` list of many lines that must change its length. The message gives the key and the form to write.

For example: "`budgets.guide`: upgrade cannot edit this form; write it as a table with a header, such as `[budgets.guide]`, ... by hand, commit the change, then run `spec-dna upgrade` again". Edit the file with the 0.5 names, because the 0.5 reader of `upgrade` refuses a 0.6 name. Commit the edit, because `upgrade` reads `HEAD`.

These limits apply:

- A link from a file that is not a document stays as it is. Examples are `README.md`, an instruction file and a file outside the roots. The link goes to a moved file. `upgrade` counts these links (`outside_links`) and does not rewrite them. `check` does not read them. Search for the old paths, and fix the links.
- A link to a folder stays too, if the folder of a change moves or the document that the folder gives changes (`folder_links`).
- In the locked text of an accepted decision, `upgrade` writes only the destination of a [rename](diagnostics.md#the-links-of-a-locked-text). Another link stays, also when its old destination is then broken. The report has a `note:` line for each one.
- A file with CRLF line endings that moves gets the new block of `aliases` with LF line endings. `mv` does the same.
- `git log --follow` can lose the history of a small change that `upgrade` moves, because the same commit edits its front matter and links. [The upgrade guide](guides/upgrade-0.5.md#commit-the-result) gives the advice.
- If the first write step fails, empty folders can stay. Git does not show them.
- `status`, `next` and `finish` read a lifecycle base that pins a version before 0.6.0 with the rules of 0.6. `check` does not.

## adopt

```text
spec-dna adopt [--dry-run] [--answers <file>] [--json]
```

`adopt` puts the binding documents of a project into the layers that `context` serves to each target, and it holds the budget debt. Run it after `init`, on a clean tree (a file with the git flag `assume-unchanged` or `skip-worktree` and an edit is not clean). The reasons are in [ADR 0045](adr/0045-the-adopt-flow-and-the-binding-rules.md) and [ADR 0047](adr/0047-budget-debt-and-the-split-of-a-document.md).

This version has 2 steps: [binding rules and top files](#candidates), then [budget debt](#budget-debt).

`adopt` does these things in sequence:

1. It reads the committed tree (`HEAD`).
2. It lists the candidates and the documents in debt.
3. It takes an answer for each change: from the terminal, or from the answers file.
4. It builds the whole plan and proves it.
5. It writes. It moves a file with `git mv` and stages each file that it writes.

It never commits, never deletes a document and never changes `AGENTS.md` or `CLAUDE.md`. It changes `spec-dna.toml` only in [a run of its own](#the-budget-keys).

| Option | Meaning |
| --- | --- |
| `--dry-run` | Print the candidates, the plan of the answers and the proof, and write nothing |
| `--answers <file>` | Take the answers from a TOML file, and ask no question |
| `--json` | Print [one JSON object](#the-object-of---json) in place of the text |

`--json` asks no question, so it needs `--answers` or `--dry-run`.

Without a terminal, `adopt` needs `--answers` or `--dry-run`. In other cases it stops with exit code 2. It needs none if no candidate can get a type, no document in debt can be split and the budget keys are written.

If 1 document or more of the committed tree is not valid UTF-8, `adopt` stops with exit code 1, also with `--dry-run`, and writes nothing. The message names the path of each such document. A write would change each byte that is no UTF-8 into the replacement character (U+FFFD). Convert the file to UTF-8, commit, and run `adopt` again.

### Candidates

A candidate is a document with 1 or both of these signals:

- `AGENTS.md` or `CLAUDE.md` at the top of the repository names it, by its path or by a link.
- Its file name or title has a word of the word list.

The list shows the candidates with 2 signals first, then by path. Each entry gives the id, the type, the status, the size, the signals and the offered types.

The word lists are whole words in any case. The English list always applies. The list of the `language` of the project applies too.

| Language | Words |
| --- | --- |
| English | `invariant`, `invariants`, `principle`, `principles`, `rule`, `rules`, `guideline`, `guidelines`, `convention`, `conventions`, `constitution`, `glossary`, `terminology`, `terms`, `architecture` |
| `de` | `invarianten`, `prinzipien`, `grundsätze`, `regeln`, `richtlinien`, `konventionen`, `glossar`, `terminologie`, `architektur` |
| `es` | `invariantes`, `principios`, `reglas`, `convenciones`, `glosario`, `terminología`, `arquitectura` |
| `fr` | `principes`, `règles`, `glossaire`, `terminologie` |
| `pt` | `invariantes`, `princípios`, `regras`, `convenções`, `glossário`, `terminologia`, `arquitetura` |
| `ru` | `инварианты`, `принципы`, `правила`, `соглашения`, `глоссарий`, `терминология`, `архитектура` |
| `ja` | `不変条件`, `原則`, `規約`, `ルール`, `用語集`, `アーキテクチャ` |
| `zh` | `不变量`, `原则`, `规则`, `规范`, `术语`, `架构` |

A word of `ja` and `zh` matches anywhere in the file name or title. For another language, only the English list and the instruction files count.

A document that has another name is not on the list. Name it in the answers file.

### Offered types

| The document | Offered types |
| --- | --- |
| A `procedure` in force | `rule`, `requirements`, `interface` |
| A `requirements` document in force | `rule`, `interface` |
| A `rule`, an `interface` or a `decision` in force | none: it keeps its type |
| A document that is not in force | `rule`, `product`, `system`, `terms` |
| A `product`, `system` or `terms` document with no `applies-to`, or at another place than its top file | its own type |

These limits apply:

- `product`, `system` and `terms` need a layer with a top file of that name, and the root has no such file yet.
- A document with requirements gets no top type.
- A document that is not in force and is over the hard budget of a type cannot get that type. Split it first with `spec-dna mv <doc>#<section> <new doc>`.
- A document in a root of one type moves to [another root](#the-new-root-of-a-type-change). The list shows why a document cannot move.
- An inactive document, a stub, a generated index and a document of a change are no candidates.
- `types` of `spec-dna.toml` and the layers limit the list.

### Budget debt

The debt is the set of documents over their hard budget. `adopt` lists each one with its size, its budget and the number of level 2 sections that can move. It does not split a document on its own.

For each document that you select, `adopt` splits it as [`mv <doc> --split`](#mv) does: one new document for each level 2 section. A decision keeps its locked text, so only its amendment and history sections move, into a research document. A link of a locked text to a moved section takes the new place.

These documents need no change, and a `note:` line names each one:

- a document that is not over its hard budget;
- a document with no section that can move.

These splits cannot be made, and they [stop the run](#the-change-and-the-proof):

- the split of a document that the same run gives another type. In 1 change, `check` gives SD205 for a type change with a split. Set the split to `keep`, merge the type change, then split the document;
- a split that fails a check. In `strict`, for example, a part over the hard budget is a new SD704.

In `lite` and `standard`, a part over the hard budget is debt, and a `note:` line names it.

#### The budget keys

`adopt` writes `growth = 0` and `amendment-growth = 4000` into the table `[budgets]`. It keeps an `amendment-growth` that the file has. The meaning of the keys is in [config.md](config.md).

A change of `spec-dna.toml` is a pull request of its own (SD503). So the documents change first. A run with a document change does not write `spec-dna.toml`, and the output says so. A run with no document change writes only `spec-dna.toml`. Merge the documents before you commit `spec-dna.toml`: on 1 branch, `check --base` sees both and gives SD503.

`adopt` adds the keys under a `[budgets]` header, or adds the table at the end of the file. For another form of the budgets, such as an inline table, it writes nothing, prints the 2 lines and exits with code 1.

### The answers file

The answers file is TOML with up to 3 tables. A key of `[types]` or `[split]` names a document by its id, an alias or its path. A document that the file does not name gets no change. Keep the file outside the repository, or commit it: an untracked file makes the tree not clean.

| Table | Value |
| --- | --- |
| `[types]` | A type, or `keep` for no change |
| `[split]` | `split`, or `keep` for no change |
| `[budgets]` | `hold = true` writes [the budget keys](#the-budget-keys) |

```toml
[types]
"procedures/coding-rules" = "rule"
"docs/notes/glossary.md" = "terms"
"procedures/release" = "keep"

[split]
"requirements/billing" = "split"

[budgets]
hold = true
```

A key that names no document, and a type that the list does not offer, stop `adopt` with exit code 2. A second run can read the same file: the old path resolves by the alias of the move. A file whose old id was [no alias](#the-new-root-of-a-type-change) is the exception. Its old path names no document, so remove that line.

### The change and the proof

`adopt` changes each type as [`mv <doc> --type`](#mv) does. Thus it adds the required headings, and it moves a file whose place gave its old type, also out of a root of one type. The plan shows the new path. It moves a `product`, `system` or `terms` document to the top file of its root and gives it `applies-to: ["**"]`. From a root of another type, the top file is the one of the [new root](#the-new-root-of-a-type-change). It edits each link to a moved file in the documents.

The answers are one request. If a change of the answers cannot be made or fails a check, `adopt` writes nothing and exits with code 1. It names each such document with the reason under `Cannot apply`. Set each one to `keep` and run `adopt` again. In a terminal, answer with no type or no split. In `strict`, for example, a procedure with a bold requirement and no test cannot become a rule (SD608). A dry run shows the same result. A document that needs no change, such as one that has the type already, does not stop the run.

`adopt` checks the selected documents in the sequence of their paths, each with the documents that passed before. So if 2 documents have the same id (SD201) and both would move, the second one fails. Set it to `keep`, and move it [after this change is merged](#the-new-root-of-a-type-change).

The proof of the plan is this, for the changes of both steps together:

- Each id and alias still resolves.
- Each requirement still resolves to the same requirement, also by each alias of its document.
- Each accepted decision keeps its locked text and, by SD405, its links.
- `check` has no new error.

`adopt` writes only a plan that passes. The proof does not read a link in a file that is a symbolic link, so `check` can give SD102 for such a link after `adopt`.

In a locked text, `adopt` changes a link destination only for a rename of the change. It keeps each other link, even if the link then finds no file, and a `note:` line names it. An example is a link to 1 of 2 documents that have the same id.

`adopt` follows a link in each form that [`mv`](#mv) follows ([The forms of a link destination](#the-forms-of-a-link-destination)).

If a document becomes a rule, and 1 line or more of it have a token of a `legacy-keys` pattern that `check` does not read as a requirement, `check` gives SD806 for it, and `stats --order` counts these lines as unread. This is the case for a document with no list item that starts with a bold key. A `note:` line names each such document, with the number of its lines, the first 5 line numbers of the new file and the token of each. If SD806 is off in the configuration, the line does not say that `check` gives SD806. Write each requirement as a list item that starts with its bold key. `--json` has the line in `notes`.

The line ends and the first character of a file stay as they are in the committed text. With `core.autocrlf = true`, `adopt` writes the line ends of the committed text, so a CRLF file on disk gets LF. If a file has CRLF at each line end, the lines that `adopt` adds have CRLF, also in a part of a split. If a file that `adopt` must edit starts with a byte order mark (BOM), the command stops, changes no file and names the file. The exit code is 1, and it is 4 for a document that a `[split]` answer splits. This holds for a note that links to a moved file too: `adopt` changes its link, so it must edit it. A link that `check` reads and that `adopt` cannot write stops `adopt` with exit code 1 ([The forms of a link destination](#the-forms-of-a-link-destination)). A split follows the rules of [Split a document by its sections](#split-a-document-by-its-sections) for the definitions of references and for the anchors of sections with a twin. The reader of the front matter does not read a front matter after a BOM. Remove the BOM, commit, and run `adopt` again.

A document in force that becomes a rule over the budget of a rule is budget debt, and `check` gives no error for it ([SD704](diagnostics.md#budgets-sd701-to-sd704)). Requirements that move into `rules` or `interfaces` change a high-risk layer, but a requirements document that becomes a rule or an interface keeps each key, so `check` gives no SD917 and no SD921 for the move. A document whose bold items `check` first reads as requirements after the move, such as a procedure, does give them, and in `strict` they are errors. Then write a `higher-risk` intent first.

### Output

The output has these parts:

- the candidates and the budget debt;
- `Changes`, with one line for each document and for each file with an edited link;
- or `Cannot apply`, with the reason of each document, and no `Changes`;
- a `note:` line for each thing that you must still do, such as an old path that `AGENTS.md` names;
- [`stats --order`](#stats---order) before and after the changes. A run with `Cannot apply` does not print it.

The line `each request` of `stats --order` after the changes gives the characters that `context` will give the rules and top files for each target in each request. `adopt` computes it from the plan, with the answers, before it writes and also in a dry run. When the plan changes documents and this line says `short entries` (their full text is over the share), a `note:` line warns:

```text
note: the rules and top files for each target have 52000 characters in full, over the share of 4000; each request gets them as short entries, 3080 characters
```

The full text is over the share of [The share of the rules and top files](#the-characters-of-each-request), so `context` serves each of them as a short entry. The example has the share of a half. A run that changes no document gives no such note. `--json` has the note in `notes`, and the numbers in `per_request` of `order.after`.

#### The object of `--json`

With `--json`, stdout has one object on one line. An error message of exit code 2, 3 or 4, and of a tree or a path that stops the run, goes to stderr as without `--json`.

| Key | Value |
| --- | --- |
| `version` | The version of spec-dna |
| `dry_run` | `true` with `--dry-run` |
| `written` | `true` if the run wrote files |
| `candidates` | For each candidate: `path`, `id`, `type`, `status` (or `null`), `characters`, `named_by` (the instruction files that name the document, or an empty list), `word` (the matched word of the list in its file name or title, or `null`), `offers`, and `blocked` with `type` and `reason` |
| `debt` | For each document over its hard budget: `path`, `id`, `type`, `characters`, `hard`, and `sections` that can move |
| `budgets_held` | `true` if `spec-dna.toml` holds the debt before the run |
| `changes` | For each document that changes its type: `path`, `to` (the new path), `type` (the new type) and the `lines` of the change |
| `splits` | For each split: `path`, `parts`, and the characters `before` and `after` |
| `config_only` | `true` if the run writes only `spec-dna.toml`, as in [`import --json`](#import) |
| `edited` | The other files that change for their links |
| `failed` | For each change that cannot be made: `path` and `reason`. It is not empty only with exit code 1 |
| `notes` | The texts of the `note:` lines |
| `order` | `before` and `after`, each as [`stats --order --json`](#stats---order) |

If `failed` is not empty, `changes`, `splits` and `edited` are empty, `config_only` is `false`, and `after` is equal to `before`.

| Code | Meaning of `adopt` |
| --- | --- |
| 0 | A write, a dry run, or nothing to change |
| 1 | A change of the answers that cannot be made or fails a check, also in a dry run. A tree that is not clean, a repository with no commit, or a path that git ignores or that goes through a symbolic link |
| 2 | Usage error: no terminal and no `--answers`, `--json` with no `--answers` and no `--dry-run`, a bad answers file, a type that the list does not offer, or an option that `adopt` does not have |
| 3 | No project, a bad `spec-dna.toml`, or another pin |
| 4 | A git or write error |

## adopt --system

```text
spec-dna adopt --system [--write] [--json]
```

`adopt --system` finds the parts of a repository and prints the draft of a LikeC4 source for the system model ([ADR 0064](adr/0064-the-system-model-in-a-real-project.md), [the guide](guides/system-model.md#start-with-a-draft)). It is a run of its own. It takes `--write` and `--json`, and no other option of `adopt`. It needs no table `[system]` and no clean tree. It reads the files that git tracks or does not ignore, so a folder that git ignores gives no candidate. Without `--write`, it changes no file.

`--write` with no `--system`, and another option of `adopt` with `--system` (such as `--dry-run`), give exit code 2.

### The candidates

A candidate is a directory below the root that holds one of these files: `package.json`, `Cargo.toml`, `go.mod`, `pyproject.toml`, `pom.xml`, `build.gradle`, `build.gradle.kts`, `composer.json`, `Gemfile` or `Dockerfile`. A directory that a service of a compose file names as its build context is a candidate too. A service that has an `image` and no build is a candidate with no directory. A service whose build context is the root of the repository is a candidate with no directory too ([the root service](#the-root-service)). The command reads the compose files `compose.yaml`, `compose.yml`, `docker-compose.yaml` and `docker-compose.yml` of the root only.

These are no candidate:

- The root as a directory. A manifest or a `Dockerfile` in the root gives no candidate, and no container has the `paths` of the root. A service with the root as its build context is the exception: it is a container with no `paths`.
- A directory below another candidate. The draft lists it in a comment, and the element of the outer directory owns it.
- A directory with a quote, a backslash, a glob character (`*`, `?`, `[`, `]`, `{`, `}` or `!`) or a control character in its path.
- A build context that the command does not read, and a build context with no file in the tree.

### The forms of a compose file

The reader takes lines, not YAML. It reads the key `services` of the top level, and for each service these forms:

- `build: <dir>`, and `build:` with `context: <dir>` below it. A leading `./` and a last `/` do not count. A value of `.` or `./` is the root ([the root service](#the-root-service)).
- `image: <name>`.
- `depends_on:` as a list (`- name`), as a map (`name:` with other keys below it), or as a flow list (`[a, b]`).
- The merge key `<<` ([the merge key](#the-merge-key)).

A form that the reader does not take gives no candidate and no comment. These forms are not read: a service in a flow map, a service line that has a value other than an anchor (such as a scalar), an alias as the value of a key (such as `image: *img`), an `image:` with no value, with `null` or with `~`, and a build context with `$`, `:` or `*` in it. A service with `extends` gives no candidate and no comment, because it can get a build or an image that the reader does not see. A build context that leaves the repository gives no candidate. A service whose build is not read gives no candidate, also if it has an image.

#### The merge key

A service can have the key `<<` with 1 alias (`<<: *base`), a list of aliases (`<<: [*a, *b]`) or a block list of aliases (`- *a` below `<<:`). An alias names an anchor of the same file, that is a line `key: &name` with a block mapping below it (a name is any text after `&` or `*` up to a space, a comma or one of `[]{}`), such as `x-base: &base` at the top level or `web: &web` in a service. The anchor must come before the alias in the file. The service takes the keys `build`, `image` and `depends_on` of each mapping as defaults:

- A key of the service wins over the same key of a mapping. The keys are not joined: a `depends_on` of the service replaces the list of the mapping.
- For a list of aliases, the first alias wins over the next ones.
- A mapping can have a merge key too. The reader follows at most 4 anchors in a chain. A key of the mapping wins over a key that it merges.

The work for 1 service is bounded: the reader counts each line of an anchor mapping that it reads (a mapping that it meets again counts again), and a service that needs more than 10000 lines gives nothing. A service that merges a name with no anchor, a scalar or a list, an anchor that loops, a chain of more than 4 anchors, or 2 merge keys in 1 service gives no candidate and no comment, as a service with `extends` does. A service line that has only an anchor (`web: &web`) is a service: the reader reads its keys as for any service, and it is also the mapping of the anchor. A line `key: &name` on another key, such as `x-base` or a key below `volumes`, only gives defaults and is no service. A service line with an anchor and another value (`web: &web {build: ./web}`) is not read.

### The draft

The draft is the text of 1 LikeC4 source. It has 4 parts:

- A comment that says that `spec-dna adopt --system` wrote it, and that a person must edit it.
- The block `specification` with the kinds `system` and `container`.
- The block `model`. It has 1 element of the kind `system`, named after the repository ([the name](#the-name-of-the-system)), and 1 element of the kind `container` for each candidate. The candidates are in the order of their paths, and the services with no directory come last. A container with a directory has the metadata `paths` with the glob `<directory>/**`. A container of a service with no directory has no `paths`, and a comment above it names its image. A root service has the comment `// build context: the root of the repository` in place of the image.
- The block `views`. The view `index` shows the system. The view `containers` is `of` the system, and it shows its containers.

The draft draws no relation: each relation that the command finds is a comment ([the comments](#the-comments-for-the-relations)).

The id of an element has only lower case ASCII letters, digits and `_`, and it starts with a letter. The command makes it from the name of the directory (its last part) or from the name of the service:

| Name | Id |
| --- | --- |
| `my-app`, `v1.2` | `my_app`, `v1_2` |
| `3d` | `app_3d` |
| `---`, `日本` | `app` |
| `éa`, `aé` | `a`, `a` (the second gets `a_2`) |
| `view` (a word that LikeC4 1.62.0 reserves) | `view_` |
| 2 directories named `api` | `api`, `api_2` |

Only the lower case ASCII letters and the digits of a name stay. A run of other characters, such as `-`, `.` or a letter that is not ASCII, becomes 1 `_`, and a `_` at the start or at the end is dropped. A capital letter becomes lower case. The title of an element is the name as written. The tests run the draft of each such name with LikeC4 1.62.0.

### The root service

A service whose build context is the root of the repository (`build: .`, `build: ./`, or `build:` with `context: .` or `context: ./`) is a container with no `paths`. Its title is the name of the service, and the comment `// build context: the root of the repository` is above it. A service that has a root build and an `image` is a root service too. The `depends_on` of a root service, and the `depends_on` of another service on it, stay in the draft as comments for the relations. Another form of the root, such as `././`, is not read.

### The name of the system

The element of the kind `system` has the name of the repository for its id and its title. The URL is the first value of `remote.origin.url` in the git configuration (the fetch URL, when the remote has 2 URLs). The name is the last segment of the URL, with no query (`?`), no fragment (`#`), no last `/` and no `.git`. A URL in the form `host:path/name.git` gives `name`, and so does `https://user:token@host/owner/name.git`. The command uses the name only if it has only letters, digits, `.`, `_` and `-`: a URL with a user name or a token in its last part, a URL with no path (`https://user:token@host`), and a name with `%` or a space give no name, and the next source gives it. The command prints the name and no other part of the URL. It does not use the network. If the repository has no remote `origin`, or the URL gives no name, the name is the name of the folder of the main checkout. This is the parent of the common git folder when that folder is named `.git`, so a worktree has the name of its main checkout and not the name of its own folder. Else the name is the name of the folder of the root. The id follows the rules of the table above.

### The comments for the relations

At the end of the block `model`, after the system element, the draft has 1 comment line for each relation that the command finds, for the person to confirm. A line has the form `// <system>.<from> -> <system>.<to> '<reason> in <file>'`. If a person removes the `//`, the line is a relation of the model. The tests do this for the drafts of a compose layout and a Cargo layout, and `system build` with LikeC4 1.62.0 gives exit code 0 and has each relation in the export. The command finds 3 kinds:

- A `depends_on` entry of a service of the compose file, in `depends_on in <compose file>`. The element of a service is the element of its build directory, or the element of the service.
- A dependency of a `package.json` (`dependencies` and `devDependencies`) on the `name` of the `package.json` of another candidate, in `dependency in <path>`.
- A `path = "<directory>"` in a table of dependencies of a `Cargo.toml`, when the directory is another candidate, in `path dependency in <path>`.

A relation of another source gives no line. A line that would name an element as its own source and target is not written. The comment lines are the only place where a relation shows. After the block `model`, a comment `// <directory> is inside <directory>` lists each directory that is below another candidate.

### Write the file

With `--write`, the command writes the draft to `<model>/model.c4`. `<model>` is `[system] model`, or `docs/system`. It writes no other file, and it does not change `spec-dna.toml`: a change of the configuration must be alone in its pull request (SD503), so the command prints the lines to add. The write is atomic.

The command stops with exit code 1 and writes nothing in these cases:

- The folder `<model>` holds a file with the extension `.c4` or `.likec4` that git tracks or does not ignore.
- The file `<model>/model.c4` exists, also if git ignores it. The command never replaces a file.
- A link is in the path. `system build` refuses such a path in the same way.

The command stops with exit code 3, also without `--write`, if `[system] model` is absolute or has a `..` part: the configuration reader refuses it. With `--write` it stops with exit code 3 and writes nothing if `[system] model` is `.git` or starts with `.git/`. The command compares the name as written, so on a file system that ignores letter case, `.GIT` is not refused.

After a write, the command prints these lines to the standard error. Add the lines to `spec-dna.toml` in a change of their own, and then run `spec-dna system build`:

```text
spec-dna: wrote docs/system/model.c4. Edit it. If spec-dna.toml has no [system] likec4, add
these lines in a change with no other file:
[system]
likec4 = "1.62.0"
Then run `spec-dna system build`.
```

### Output

The draft goes to the standard output, with or without `--write`. The notes go to the standard error. With `--json`, the command prints 1 object in place of the draft:

| Key | Value |
| --- | --- |
| `model` | The folder of the model |
| `draft` | The text of the draft |
| `written` | `true` if `--write` wrote the file |
| `candidates` | A list of objects with the keys `id`, `path` (`null` for a service with no directory) and `sources` (the files that gave the candidate) |

| Code | Meaning of `adopt --system` |
| --- | --- |
| 0 | The draft is printed, and the file is written if `--write` is given |
| 1 | `--write` is refused: a source or the file exists, or a link is in the path |
| 2 | Usage error: `--write` with no `--system`, an option of `adopt` other than `--write` and `--json`, or an argument |
| 3 | No project, a bad `spec-dna.toml` (also a model path that leaves the repository), another pin, or with `--write` a model folder inside `.git` |
| 4 | A git or write error |

### What it does not do

The command does not draw a relation, a component or a view beyond the 2 views. It does not read a YAML file other than a compose file of the root. It does not change `spec-dna.toml`, and it does not run LikeC4. `init` does not call it.

These limits stay:

- Two compose files in the root can have a service with the same name. A `depends_on` then goes to the first service of that name, so a comment can name the wrong element.
- The reader of a `Cargo.toml` takes the text of a line up to the first `#`, so a path with a `#` in it is not read right.
- Two compose files in the root can have a service of the same name, and the command does not merge them. What happens depends on the first service (the files are read in the order `compose.yaml`, `compose.yml`, `docker-compose.yaml`, `docker-compose.yml`) and on the later one:
  - An earlier service with a directory and a later root service (`build: .`), or the reverse: the draft has 2 containers with the same title. The second one gets the id `<name>_2`, and the `depends_on` of the root service go to it.
  - An earlier service with an image only and a later root service: the draft has 1 container, with the image comment. The root service gives nothing, so its `depends_on` is lost.
  - An earlier root service and a later service with an image only: the draft has 1 container, the root one. The image comment is not there.
- The name of the system comes from the git configuration that git reads for the repository. A `remote.origin.url` in the global or the system configuration names the system too. If the repository has a separate git folder (`git init --separate-git-dir`) that is named `.git`, the system gets the name of the folder that holds it. A separate git folder with another name gives the name of the folder of the root.
- A merge list written on 2 lines (`<<: [*a` and then `, *b]`) gives only the first alias. The reader takes 1 line for the key, so it drops the second alias, and it prints no message.
- The limit of 10000 lines counts lines, not bytes. A very long line of an anchor that a service merges many times takes time in proportion to the length of the line.
- The reader keeps the draft in memory. A compose file with thousands of services that each merge thousands of `depends_on` entries gives a very large draft and needs much memory. The limit of 10000 lines bounds the time to read a service, and not the size of the draft.

## import

```text
spec-dna import speckit|openspec [--dry-run] [--skip-open] [--areas <file>] [--keep none|research] [--json]
```

`import` moves a project of Spec Kit or OpenSpec into the layout of spec-dna, in one diff that a person can read. It reads the layouts of Spec Kit 1.4.1 and OpenSpec 2.0.0. On 2026-12-11, it also imported a small project of Spec Kit 1.5.0 and of OpenSpec 2.3.0. The reasons are in [ADR 0014](adr/0014-import.md).

It needs a project that `init` made. Without `spec-dna.toml` it stops with exit code 3 and says `run spec-dna init first`. It reads the committed tree (`HEAD`), and it starts only from a clean tree (as for `upgrade`, an edit in a file with `assume-unchanged` or `skip-worktree` is not clean), also with `--dry-run`. It computes the whole plan in memory, runs the proof, and then writes. It never deletes a file and never commits. A second run after the commit prints `spec-dna import: nothing to change`.

| Option | Meaning |
| --- | --- |
| `--dry-run` | Print the same plan and run the same proof, and write nothing. The lines say `would move` and `would write` |
| `--skip-open` | Do not read an open feature or an open change. They stay in place, and each of their files is `skipped`. An open feature that is still a template then does not stop the import |
| `--areas <file>` | A TOML table `[areas]` that maps the name of a source folder to one area folder: `"001-photo-albums" = "media"` for Spec Kit, and `auth = "media"` for OpenSpec. The target is `<requirements folder>/<area>/<name>.md`, and the delta lines name the same id. The file stays outside the repository. A pair of areas that differ only in case, also against `areas` of `spec-dna.toml`, is exit code 1 |
| `--keep none` | The default. An archived change and the extra files of a feature stay in place, and the report counts them |
| `--keep research` | Move each Markdown file of an archived change, and each extra Markdown file of a feature, with `git mv` to `<research folder>/imported/<source folder>/<file>`, as one `research` document. A file that is not Markdown stays, and the report names it. The layer `research` must exist. Without it, the command stops with exit code 2 and names `spec-dna layer add research --types research`. The moved files stay search hits, but `context` never serves them |

### What moves and what is written

A source that gives one target moves with `git mv`, and the plan then edits the file in place. It keeps its old id as an alias if it was a document before (its root covers it).

A target goes to the folder of the layer that holds its type. That folder is in a root of that type, else in the first mixed root. An example of such a root is the root `specs` of the type `requirements` that `init` writes for Spec Kit. If a layer holds a type and no root can hold it, the first run adds a root `docs` of the type `mixed` to `spec-dna.toml`. With no such layer, the command stops with exit code 2 and names `spec-dna layer add <layer> --types <type>`.

The current truth gets `status: active`. A source can already be a document of the project (when `init` made its folder a root). If the plan writes such a source and does not move it, the source gets the line `moved-to` in its front matter. Its first target gets its id as an alias. The `git rm` of the report then loses no id (SD202).

| Source | Target |
| --- | --- |
| Spec Kit: `.specify/memory/constitution.md` | `rules/constitution.md`. `Core Principles` becomes `Rules`, and each principle (a level 3 heading) is a requirement with the slug of its heading as key, with no leading numeral. A file with the template placeholders, or with no `Core Principles` heading, is skipped with its reason |
| Spec Kit: `specs/<digits>-<name>/` with a `tasks.md` that has a task and no open task (a done feature) | `requirements/<name>.md`, moved from `spec.md`. The `FR-nnn` lines stay as they are, through the legacy key `FR-{n}`. `<digits>-<name>` is an alias. `tasks.md` stays |
| Spec Kit: a feature with an open task, or with no task line, or with no `tasks.md` (an open feature) | `intent/<name>/intent.md` (status `draft`, class `higher-risk`), `spec.md` and `plan.md`, written. The user stories are the intent, and each other section is a sub-section. Each `FR-nnn` line is a delta line `ADD requirements/<name>#fr-nnn`. A marker `[NEEDS CLARIFICATION: text]` goes from the sentence to an item of `Open questions`. Each task `T001 [P] [US1] text in path` is `- [ ] t001: text. Files: path.`, and the task has no `Verify:` label. The sources stay |
| OpenSpec: `openspec/specs/<domain>/spec.md` | `requirements/<domain>.md`, moved. Each `### Requirement: <Name>` is a requirement with the slug of the name as key. Each `#### Scenario:` is a nested item below it. `<domain>` is an alias |
| OpenSpec: `openspec/changes/<name>/` | `intent/<name>/intent.md`, `spec.md` and `plan.md`, written. `Why` is `Why now`, `What Changes` and `Impact` are the intent, and another heading is a sub-section. `design.md` is the section `Design`, and `tasks.md` is `Order` (a task `1.1` is `t1-1`). The delta spec gives `ADD`, `CHANGE` and `REMOVE` lines, with the hash of the imported text. The section `Scenarios` holds the scenarios, the reason and the migration of a removed block, and a `Purpose`. The sources stay |
| OpenSpec: a change with `RENAMED`, or with a block that has no base requirement | Stays in place, with a report line |
| OpenSpec: `archive/`, `config.yaml`, `project.md`, `.openspec.yaml`, `schemas/`; Spec Kit: `.specify/` files | Stay in place. `--keep research` moves the Markdown files of an archive |

The import changes no sentence. A line that the target rejects stops the proof. For example `- **SC-001**: ... MUST ...` gives SD203, because the key is no slug and no legacy key. The message names the line and 2 fixes: add the pattern to `legacy-keys`, or remove the bold key in the source and commit.

A link that is broken in the source gives SD102, and it stays broken. The plan edits each relative link of a moved or written file so that it goes to the same file. It also edits each link of a document of the project to a moved file. In the locked text of an accepted decision, `import` writes only the destination of a [rename](diagnostics.md#the-links-of-a-locked-text). Thus a link to a source outside the roots stays, and the report has a `note:` line for it. A link of a file that is no document stays, and the report counts it.

The plan can need a change of `spec-dna.toml` (the legacy key `FR-{n}`, an area of `--areas`, or a type that the `types` list lacks). In this case, the first run writes only that file, because SD503 rejects it together with other files. Commit it in a pull request of its own, and run the command again. An open feature or an open change becomes a draft intent, spec and plan. A draft needs no approval, so it gives no SD910.

After `init`, the folder of an unfinished feature can be a root of the type `requirements`, so its documents are in force. The plan then turns such a document into a document of a change under the same id. SD205 reports it, because `check` cannot tell this from a hand edit. `import` prints one `note:` line for each such document. The note names the path of the document before the import, and says that `check` reports SD205 for it in this change. To pass:

1. Set `SD205 = "warning"` in `[rules]`, in a change of its own.
2. Merge the import.
3. Remove the rule.

### The proof

The proof has 6 steps and stops the write (exit code 1) if one fails. It does not claim byte equality.

1. Each requirement of a source has one target requirement or one target delta line, and the normal forms of the sentences are equal. The normal form joins the white space and removes the link destinations, the alias markers and a marker `[NEEDS CLARIFICATION: ...]`. The proof also checks that the open question holds the text of the marker. It reads the sentence of the target from the parse of the planned text.
2. Each source file has exactly one state: `moved`, `written`, `kept` or `skipped`. A kept or skipped file is not moved and not written.
3. Each id of the project before the import resolves to the same document.
4. `check` on the new tree gives no new error of the codes SD101 to SD106, SD201 to SD204, SD301 to SD306 and SD401 to SD405. The report counts the other new findings, such as SD608.
5. The plan on the planned tree is empty. A second run writes nothing.
6. No line of a source vanishes. The proof removes the link destinations, the bold markers and the backticks of a source line, and joins its white space. The result must be in one line or one paragraph of a target, or in the sentence of a requirement. A line with a word of BCP 14 (`MUST`, `SHALL`, `SHOULD`, `MAY`, also with `NOT`) that no target holds stops the write. The message names the file and the line. Another line that no target holds is listed in the report as `dropped`.

    A heading needs no copy. The proof compares a task line on its text. The reason is that the reader moves its id, its marks and its path (a final group in parentheses stays in the text). The reader keeps these as plain text:

    - a line of a `tasks.md` that is no task;
    - the text before the title of a spec;
    - the text of a delta spec outside its blocks.

The proof also counts the scenario headings of the source and of the target of an OpenSpec spec, because no hash covers a scenario.

### Output

The text has one line for each source file: `moved <from> -> <to>`, `wrote <to> (from <sources>)`, `kept <path>: <reason>` or `skipped <path>: <reason>` (`would move` and `would write` for `--dry-run`). Then come one line `pair <from> -> <id>` for each requirement, the line `proof: ok (<n> requirements, <n> scenarios, <n> ids)`, the report, `to commit: git add -A -- <paths>` and `to remove the sources: git rm -r -- <paths>`. The output has no diff: run `git diff` after the write.

The report says when a moved file has an edit that is too large for a git rename (a similarity below one half). This happens for most OpenSpec domain specs, because each requirement heading becomes a list item. The constitution is a small case. `git rm` names the files that the plan wrote, and a folder only if it holds no kept file. A source file that is not valid UTF-8 stops the plan (exit code 1). A target that differs from an existing file only in case stops it too.

With `strict`, SD608 is an error for each imported active requirement, and with `--skip-open` SD917 and SD921 are errors too. The report names them.

With `--json`, the command prints one object with these fields:

- `version`, `source` (`speckit` or `openspec`), `dry_run` and `config_only`;
- `sources`, each with `path`, `state`, `to` as a list and `reason`;
- `pairs`, each with `from` as `<path>:<line>`, `id` and `delta` (the slug of the change or `null`);
- `proof` (`ok`, `requirements`, `scenarios`, `ids` and `failures`);
- `report` (`errors` with `code` and `count`, `outside_links` and `notes`).

A run that writes only `spec-dna.toml` has `config_only: true`, and its `sources` and `pairs` are empty. A failed proof prints the object, and the exit code is 1.

### Known limits

- The check of the lines (step 6) compares text as it is in a target line or paragraph. A line that is a part of a longer line of a target counts as held. Thus it can hide a lost line with the same words, for example the text of 2 sections that have the same heading.
- Step 6 cannot see a change of the text of a task that the reader makes on purpose. A word group such as `in v2.0` after ` in ` goes to `Files` when it looks like a path.
- A moved done feature or domain spec keeps the status of its own front matter. Only a file with no `status` gets `active`. The lines of an `aliases` list that the import rewrites can show as `dropped` in the report.
- The text before the first title of a spec stays in the intent. The text under a second level 1 heading of a spec is not part of a section, so the report can list it as `dropped`.
- The tool folder of a project can be gone (all files of `.specify/` or `openspec/` moved or removed). A second run on such a project stops with exit code 3, because no layout is left to read.
- A new run cannot repair a project that holds an import of an older build (renames committed, edits lost), because the sources are gone.

An unknown layout stops with exit code 3 and writes nothing. These are the cases:

- `.specify/` is absent for Spec Kit;
- `openspec/` is absent, or `openspec/specs/` has files and no domain folder (another major version) for OpenSpec;
- a spec file that the import reads has no requirement (no `FR-nnn` line, no `### Requirement:` heading).

The message names the file, the rule and the supported version. An `openspec/` folder with no `specs/`, and a `.specify/` folder with no `specs/`, are no stop. Thus a second run after the move of each spec or after the `git rm` of the report changes nothing.

| Code | Meaning of `import` |
| --- | --- |
| 0 | A write, a dry run, or nothing to change |
| 1 | A tree that is not clean, or a failed proof. Also a stop of the plan for 2 sources with one target, or for a target that exists with other text. Also a stop for a key that cannot be made, or for a pair of areas |
| 2 | Usage error: no source, another source, another value of `--keep`, or a type with no layer (`--keep research` with no layer `research`) |
| 3 | An unknown layout, no project, a bad `spec-dna.toml` or a bad file of `--areas` |
| 4 | A git or write error. The message gives the commands that restore the tree |

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Success. For `check`: no new error (with `--all`: no error). For `eval run`: the pass rate is at least `min-pass-rate`. `hook` always exits with 0. `classify` always exits with 0 when it prints, also for a class below its proposal |
| 1 | `check` found a new error (with `--all`: any error). `evidence stamp` found an unreadable report or no report. `evidence run` stamped a program that exited with another code or refused to stamp (with no `[evidence] reports`, [evidence run](#evidence-run) exits with the code of its program). The preservation check of `mv`, `history` or `index` refused the change. `mv` also refused a link that it cannot move safely: a destination with an HTML entity, a section that moves with a label that the file defines 2 times with different text, or a footnote that clashes with one of the target. It writes nothing. The guard of `refresh` refused a document. A step of `finish` stopped. `approve` made no approval commit (a refusal, an artifact that has the approval already, or a commit that a hook changed). `accept` refused (an edit that `HEAD` does not have, a change with no plan or no intent, or a changed code). `upgrade`, `import` or `adopt` refused or its proof failed. The pass rate of `eval run` is below `min-pass-rate`. A path that a command writes is, or goes through, a symbolic link, or leaves the repository (see [Writes and symbolic links](#writes-and-symbolic-links)). |
| 2 | Usage error. Also `evidence run` with no `--` or with no program after it, or `outline` with no path. Also `transcript --change` or `--prices` with no `--cost`, or `transcript --expect` with `--cost`. Also a `transcript --change` that is not a name of a change, or a prices file of `transcript` that is not valid. Also a refusal of `layer add` from [its list](#layer-add) (it changes nothing). Also an unknown `--group` of `status`, `stats` or `context`. Also a `classify` with `--group` or with a slug that is not the name of a folder, or `stats` with neither or both of `--sdlc` and `--order`, or `stats --list` without `--order`. Also an unknown id or an unknown harness arm of `eval run`. Also `--arms` with no arm or more than 3, `--arms` with `--ab`, or `--no-isolate` with `--arms` or `--harness`. Also a `--compare` that is not 2 arms of its files, or an `index` of a place that gives no type. Also a `refresh` with `--all` and `--holds`, with no id, or with an id that is not a roll-up document. Also a `finish` with a `--holds` id that is no due roll-up document. Also a `new summary` of an area that has no folder. Also a `new` or `mv` into an area that differs from a name of `areas` only in case. Also an `import` with a missing layer for a type that it writes or for `--keep research` |
| 3 | Configuration error: no valid `spec-dna.toml`, a different version pin (see [The binary of the pin](#the-binary-of-the-pin)). Also an unknown base revision (for `log`: an unknown `--since`), or no git repository. No valid `spec-dna.toml` includes these cases: 2 names in `areas` that differ only in case, and `evidence stamp` with no `[evidence] reports`. They also include a glob of `[evidence] reports` that is absolute or has `..`, and `[evidence] reliable-for` other than `none` with no `reports`. For `check`: also a base that pins a version before 0.4.0, or that `upgrade` cannot plan. For `upgrade`: also a form that it cannot edit, or a bad `--pin-file`. For `finish`: also an `accepted` change with no base. For `import`: no project, an unknown layout or a bad file of `--areas`. For `eval run`, `--ab` and `--arms`: also an invalid eval or an estimate above the cap. Also a stop by the cap or by the floor of free space, or a `claude` that is absent. For `eval verdict --compare`: a file that is no result of `eval run --arms`, or a run of one eval in one arm that 2 files hold |
| 4 | Git or file system error. For `finish`: a write failed, and the message lists the files. For `approve`: the commit failed, and the file has its old text. For `import`: a failed `git mv` or write, and the message gives the commands that restore the tree. For `adopt`: a failed `git mv` or write. For `mv`, `index` and `history`: a document that is not valid UTF-8, and for `mv` a document with a byte order mark and a link to the moved file (`adopt` exits with 1 for a document that is not valid UTF-8). For `eval run`: the temporary folder, the copy, the base commit or the result file. For `evidence run`: the program cannot start. For `evidence stamp`, `evidence run` and `check --reports`: a folder of reports that exists and cannot be read |
| 5 | A target names no document, section or requirement. For `context`, a positional target with no extension that has the first folder of a document id also counts, as a mistyped id. Other targets with a `/` or an extension are code paths. For `refresh`: an id names no document. For `finish`, `next`, `classify`, `approve` and `accept`: no folder for the slug, and for `approve` also no file of the artifact. For `transcript --cost`: `--change` names no change. For `outline`: a path has `..`, is outside the repository, or names no file |

### Writes and symbolic links

Each command that writes a file in the repository checks each path before its first write. If a path is, or goes through, a symbolic link, or leaves the repository, the command names the path and the link, writes no file and exits with code 1. The rule applies to `init`, `upgrade`, `adopt`, `import`, `new`, `layer add`, `refresh`, `mv`, `history`, `index`, `approve`, `accept`, `finish`, `evidence stamp`, `evidence run`, `eval pack` and `eval run`. `eval pack` checks the folder `<[evals] dir>/pack` and each file in it. `eval run` checks the folder of its results and the file of `--resume` before the first run. `evidence run` runs its program before the check. When the refusal comes, the program has run, and no report gets a stamp.

With `--dry-run`, `init`, `upgrade`, `adopt`, `import`, `finish` and `mv <doc> --split` check too, so their preview is the preview of a write. The other commands check only when they write.

A dangling symbolic link at the path of a document, inside a document root, is an exception. A command that reads the corpus (for example `check`, `mv` and `history`) fails at that read with exit code 4 and the name of the path, and writes nothing. The check above does not run then.

`upgrade` and `import` with a `spec-dna.toml` that is a symbolic link stop when they parse the configuration, with exit code 3, and write nothing. The check above does not run then.

The exit code of a path that leaves the repository, with `..` or as an absolute path, depends on where the path comes from. A path that the command takes as an argument, and that must be a document id, a folder below a root or a folder below the repository, gives exit code 2 (usage error). These are `new`, `eval run --out`, `eval run --resume`, and `index` or `history` with a path that is under no document root. `mv` gives exit code 2 for a destination that is under no document root, such as `/abs/x.md` or `../../../x.md`, and exit code 1 for a destination that starts under a root and leaves the repository with `..`, such as `docs/../../x.md`. `history` gives exit code 2 for the same 2 destinations (`/abs/x.md` and `../../../x.md`). For a destination such as `docs/../../x.md` or `../x`, and a project with a layer for the type `research`, the preservation check of `history` stops the move with exit code 1, and no file is written. A path that the command builds itself, and that leaves the repository, gives exit code 1.

A command replaces a file in 2 steps: it writes a new temporary file, then it renames that file to the path. The new file has the mode of the old file.

### The binary of the pin

Each command that reads the pin of `spec-dna.toml` runs the installed binary of the pin, when these 3 facts are true:

- the pin and this binary are 3 numbers;
- the pin is 0.8.0 or later;
- the pin is older than this binary.

For example, the binary 0.12.1 runs the binary of the pin 0.8.0, 0.8.1, 0.8.2, 0.9.0, 0.9.1, 0.9.2, 0.9.3, 0.10.0, 0.10.1, 0.10.2, 0.10.3, 0.10.4, 0.11.0 or 0.12.0. The binary of the pin is the file `<versions>/<pin>/bin/spec-dna`. [Keep 2 versions](guides/upgrade.md#keep-2-versions) gives the folder `<versions>` and the install steps.

| Command | Binary of the pin installed | Not installed |
| --- | --- | --- |
| `check`, `classify`, `finish`, `approve`, `accept`, `evidence`, `refresh`, `init`, `import`, `adopt`, `eval run`, `status`, `next` | Runs the binary of the pin | Exit code 3 and the message below. `status` and `next` print nothing on stdout, also with `--json` |
| `new`, `mv`, `layer`, `index`, `history`, `context`, `show`, `log`, `stats`, `skill list`, `transcript`, `eval pack`, `eval verdict` (with no `--release`) | Runs the binary of the pin | A warning on stderr, then the rules of this binary |
| `upgrade` | Moves the pin, and runs no other binary | Moves the pin |
| `hook`, `outline`, `skill show`, `eval records`, `eval verdict --release` | No change: they read no pin | No change |

The command prints one line on stderr: `spec-dna: spec-dna.toml pins <pin>, and this binary is <version>; it runs <path>`. Then it runs the file with the same arguments, folder, streams and environment. It adds the variable `SPEC_DNA_DISPATCHED`, with the canonical path of the file. A binary that finds its own canonical path in this variable runs no other binary. Thus a copy or a link of this binary in the folder cannot start a loop. A wrapper that starts the binary on `PATH` can, so install only the release of the pin.

On Unix the command replaces its process. On Windows it waits for the file and exits with its exit code. The output, the `--json` text and the exit code are those of the binary of the pin. `check --staged` reads the pin of the git index.

The command reads the key `spec-dna` as TOML reads it, so a key in quotes (`"spec-dna" = "<pin>"`) also selects the binary of the pin. A text that is not TOML gets a scan of its lines for the key with no quotes. Other reads of the pin line read a key with no quotes only. These are the message of a configuration that does not parse, SD503, `upgrade` and the acceptance record.

A newer pin, a pin before 0.8.0, a pin that is not 3 numbers and a tree binary run no other binary. They keep the exit code 3 or the warning below. A command of the first row stops in each profile, also in `lite`. If the file exists and cannot start, the command exits with code 4 and names the file. It does the same for a file that is empty, or that starts with no script line or program header.

A tree binary is the exception: it reads no file of the folder of the versions. A file there that is no program gives exit code 3 for a command of the first row of the table. It gives the warning below for a command of the second row. The message of exit code 3 then has the same text as with no file.

A pin from 0.8.0 can be older than this binary. For such a pin, the message of exit code 3 names the install in the folder of the versions. It names no command that writes on `PATH`, such as `cargo install --force`. After its first line, it has this text, with the real folder where spec-dna knows it, else the text `<versions>`:

```text
  To use <pin>, install it as <versions>/<pin>/bin/spec-dna, and spec-dna runs it for this tree, unless this tree builds the binary of its own version (docs/quickstart.md#keep-2-versions). Download it and compare its SHA-256 with spec-dna.toml:
    <source>/releases/download/v<pin>/<asset>
    SHA-256: <sum>
  Or build it from source:
    cargo install --locked --git <source> --tag v<pin> --root "<versions>/<pin>" spec-dna
```

The message has only the line of `cargo install` when `[spec-dna-sha256]` has no sum for the asset of this binary. The same applies when `install-source` is not the default source. The first line then ends with a colon. The last sentence gives the steps to move the project to this binary. A newer pin, a pin before 0.8.0 and a pin that is not 3 numbers keep the message of 0.8.2.

A command of the second row that runs no binary of the pin prints 2 lines on stderr, when the pin differs from this binary:

```text
spec-dna: warning: spec-dna.toml pins <pin>, this binary is <version>; this output follows the rules of <version>
  <next step>
```

The second line starts with 2 spaces. It gives the next step, by the first case that matches:

| Case | Next step |
| --- | --- |
| This binary is a tree binary | `this is a tree binary; it runs no binary of the pin` |
| The pin is not 3 numbers | `the pin <pin> is not a version; run spec-dna upgrade` |
| The pin is newer | `install spec-dna <pin> on PATH` |
| The pin is 0.8.0 or later, and older than this binary | `install <pin> for its rules: <versions>/<pin>/bin/spec-dna`, with the real folder where spec-dna knows it |
| The pin is older than 0.8.0 | `run spec-dna upgrade to move the pin to <version>` |

The stdout and the exit code do not change.

A command that writes to a closed pipe, such as `spec-dna check --json | head -1`, ignores the write error. It ends with its own exit code, and it prints no error. This applies to every command.

## Cache

spec-dna keeps the parsed documents in a cache at `<git-dir>/spec-dna/index-v1.bin`, with the git blob id as the key. Thus, a commit never holds the cache, and the cache stays after a branch switch. On each run, spec-dna parses the files that differ from the git index, and the untracked files. It writes the cache to a temporary file and then renames that file. You can delete the cache at any time, or use `--no-cache`.

## All usage lines

This block holds the usage lines of `spec-dna --help`. A test compares it with the binary, so it cannot drift. The sections above give the options.

<!-- usage: start -->

```text
init [--non-interactive | --answers <file>] [--reconfigure] [--dry-run] [--root <dir>] [--approver <e-mail>]
upgrade [--dry-run] [--layout [--areas <file>]] [--pin-file <file>]
adopt [--dry-run] [--answers <file>] [--json]
adopt --system [--write] [--json]
import speckit|openspec [--dry-run] [--skip-open] [--areas <file>] [--keep none|research] [--json]
check [--base <rev>] [--all] [--lint] [--staged] [--reports]
evidence run [--json] -- <program> [<arg>...]
evidence stamp [--json]
system build [--json] [--check] [--base <rev>]
context <target>... [--path <file>]... [--budget <chars>] [--query <text>] [--group <name>] [--include-inactive]
context --query <text> [--budget <chars>] [--group <name>] [--include-inactive]
show <id>[#<anchor>] [--reports]
show --conventions <type>
outline <path>... [--json]
new <type> [<id>] [--root <dir>] [--template <name>]
layer add <name> [--types <t,..>] [--paths <glob,..>] [--files <f,..>] [--dir <d>] [--moves-to <l,..>] [--moved-from <l,..>] [--linked-from <l,..>] [--keep <k>] [--context <c>] [--max-docs <n>] [--max-chars <n>] [--max-started <n>] [--stale-days <n>]
layer list
mv <from> <to> [--stub]
mv <doc-id>#<key or section>... <doc-id or path> [--type <type>]
mv <doc> --type <type>
mv <doc> --split [--dry-run]
refresh <id>... [--holds] [--base <rev>] [--dry-run] [--json]
refresh --all [--base <rev>] [--dry-run] [--json]
history <doc-id> [<research doc id or path>]
index <dir or file> [--replace]
finish <slug> [--holds <id>]... [--dry-run] [--base <rev>] [--json]
approve <slug> intent|spec|plan|acceptance [--base <rev>] [--json]
accept <slug> [--role <name>]... [--session <id>] [--base <rev>] [--json]
accept <slug> --brief [--role <name>]... [--base <rev>] [--json]
accept <slug> --follow-up [--session <id>] [--base <rev>] [--json]
accept <slug> --follow-up --brief [--base <rev>] [--json]
next <slug> [--base <rev>]
status [--group <name>] [--base <rev>]
classify [<slug>] [--base <rev>] [--head <rev>] [--json]
log [--since <rev>]
stats --sdlc [--group <name>]
stats --order [--list] [--json]
eval run [<id>...] [--runs <n>] [--min-pass-rate <r>] [--max-total-usd <n>] [--out <dir>] [--dry-run] [--isolate] [--harness <arm>]
eval run --ab <skill|all|agents-line|accept> [--harness <arm>] [--runs <n>] [--max-total-usd <n>] [--out <dir>] [--dry-run] [--isolate | --no-isolate] [--resume <result file>] [--json]
eval run --arms <arm>[,<arm>[,<arm>]] [<id>...] [--runs <n>] [--max-total-usd <n>] [--out <dir>] [--dry-run] [--resume <result file>] [--json]
eval pack
eval verdict [--release] [--json]
eval verdict --compare <treatment>,<control> <result file>... [--json]
eval records <result file>
skill list [--json]
skill show <name> [--json]
transcript <file or dir>... [--expect <id>]... [--format claude-code]
transcript <file or dir>... --cost [--change <slug>] [--prices <file>] [--format claude-code]
hook context-meter [--levels <a,b>] [--subagent <n>]
hook fanout-cap [--cap <n>]
hook protect-tests [--mode <fix-branches|always>] [--test <glob>]...
hook subagent-card [--state <line>]... [--agent <name>]...
hook return-state [--state <line>]... [--agent <name>]...
hook fix-limit [--limit <n>] [--intent <dir>]... [--blocked <line>]
```

<!-- usage: end -->

Next: [Configuration](config.md).
