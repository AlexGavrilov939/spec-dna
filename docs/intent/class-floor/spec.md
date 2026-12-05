---
status: draft
---
# The class floor and `spec-dna classify`: spec

## Delta

None. This change adds, changes or removes no requirement, because this repository has no layer of requirements. It sets these rules. The names D119 to D123 and Q8 to Q26 are the names of [the design of 0.9.0](../../design/0.9.0.md).

### The table

Rule 1: The proposal of a change is the highest floor of the rows that apply. The order of the rows is `layer-delta`, `layer-diff`, `path`, `watch`, `size` and `owner`. With no row, the proposal of a change with an intent is `routine`. For the paths of a diff that no change holds, the proposal with no row is `small-fix` with the policy `three-class`, and `routine` with the policy `two-class`.

Rule 2: The rows `layer-delta`, `layer-diff` and `path` read the facts of SD917 of 0.8.2 (`MinimumFacts::reason` in `src/lifecycle.rs`), each with the floor `higher-risk`. Only these 3 rows set the class for the acceptance (`minimum_for` and `record_class` do not change). When only these rows apply, SD917 has the message and the fix of 0.8.2, byte for byte.

Rule 3: The row `watch` applies when a path of the diff that belongs to the change, or an item of `Files`, matches a glob of `[change] watch-paths`. Its floor is `higher-risk`. Its reason is ``"`<path>` matches `<glob>` of `watch-paths`"``. With no key, the row never applies. It sets no class for the acceptance.

Rule 4: The row `size` applies at the moment `code` when the diff of the change has more files or more lines than `[change] large-change`. Its floor is `higher-risk`. Its reason is ``the diff has <n> files and <m> lines, more than `large-change` (<files> files or <lines> lines)``, with plain digits. The files are the paths of the diff that belong to the change and that count by rule 6. The lines are the added and the deleted lines of these paths, from `git diff --numstat` with no rename detection. An untracked file of the diff adds its lines. A binary file adds 0 lines. With no key, the row never applies. It sets no class for the acceptance.

Rule 5: The row `owner` applies only to a diff with no change. A path that matches a glob of `[owners]` gives the floor `routine` and the reason ``"`<path>` has the role `<role>` of `[owners]`"``. Only `classify` shows the row. SD917 does not read it (Q19).

Rule 6: The rows `watch` and `size` read the files of the tool in this way:

- These paths never count, because `init` writes them whole: `spec-dna.toml`, the adapter skill `.claude/skills/spec-dna/SKILL.md`, the 6 agent files of the harness in `.claude/agents/` (`fallback-advisor.md`, `verifier.md`, `acceptor.md`, `Explore.md`, `implementer.md` and `code-simplifier.md`), `.claude/agents/model-team.md`, the 11 skill files `.claude/skills/spec-dna-<skill>/SKILL.md`, `REVIEW.md` when the harness of the head writes it (a level other than `none`, and `review-md` on), `.github/workflows/spec-dna.yml`, and the starter files of the evals when the head has `[evals]`.
- A path `AGENTS.md` or `CLAUDE.md` of the diff counts only when its text without the generated lines (the adapter line and the model-team line, each with its marker) differs from the base text without them.
- A path `.claude/settings.json` of the diff counts only when its JSON without the entries of spec-dna differs from the base JSON without them. The entries of spec-dna are each hook handler whose command starts with the words `spec-dna hook`, and each value and each item of `permissions.deny` that the harness of the head sets. A text that is not valid JSON counts.
- A path `.pre-commit-config.yaml` or `.husky/pre-commit` of the diff counts only when its text without the hook of spec-dna differs from the base text without it. The hook of spec-dna is the local hook with `id: spec-dna`, and a line `spec-dna check --staged` or `spec-dna check`.
- An item of `Files` counts as its text, as the row `path` reads it in 0.8.2. An item that names a path of the first point does not count. An item that names one of the 5 files of the 3 points above does not count either: for these files, only their text in the diff counts.
- Each other path counts, also a path whose file name starts with `spec-dna` and that `init` does not write, such as `schema/spec-dna.schema.json`. The row `path` reads each path as in 0.8.2.

Rule 7: The moment of a change is `code` when a path of the diff outside the folder of the change and outside `.spec-dna/` belongs to the change. Else it is `plan` when the change has a plan. Else it is `none`. Each output names the moment. Each row reads each fact that exists at each moment: the row `layer-delta` reads the delta lines of a spec also at the moment `none`, as SD917 of 0.8.2 does.

Rule 8: A path of the diff belongs to a change when the change is the only change of the diff, or when the scope of the change holds the path, as SD917 of 0.8.2 reads it. In `classify`, the paths that no change holds go into the object `diff`, with the rows `layer-diff`, `path`, `watch` and `size`, and `owner` for a diff with no change.

### SD917 and `implements:`

Rule 9: SD917 reads the table for each change with an intent whose class is `routine` or not set. It reads the rows `watch` and `size` only when the configuration of the head has their keys. For a diff with no change, it reads only the rows `layer-diff` and `path`, with the messages of 0.8.2 (Q26). The code, the name and the severities stay: off in `lite`, a warning in `standard`, an error in `strict`.

Rule 10: When the row `watch` or `size` applies, the message of SD917 is ``the class of the change `<slug>` is `routine`, below the proposal `higher-risk`: <reason>; <reason>; <reason>; and <n> more; does an approved higher-risk design hold the contract of this change?``. It names at most 3 reasons in the order of the table, and the part `and <n> more` shows only when more rows apply. The target is the target of the first reason: the id, the glob, or `large-change`. A mark in the message selects a fix of its own in `Diag::fix`: ``Raise the class of the intent to `higher-risk`. If only the rows `watch` and `size` apply and an accepted decision holds the contract of the change, name it in `implements:` of the intent and approve the intent again.`` The fix of the code stays the fix of 0.8.2.

Rule 11: An intent can have the front matter field `implements:` with one id: a document of the type `decision`, or a section of one. A value that is not a string gives SD302. SD101 reports an id that names no document or no section, and SD901 reads the field, as both read `from`. No other check reads it as a reference, because a decision is never in the folder of a change. An empty value is no field.

Rule 12: `implements: <id>` counts only when each of these is true:

- The id names a decision whose status is `accepted` in the base tree.
- The intent of the head has the status `accepted`.
- The newest approval of the intent holds the same value. With `approval = "branch"`, that approval is the newest approval commit of the branch that set the intent to `accepted`. Else it is the intent of the base tree with the status `accepted`.

With no base, the field does not count. A value that counts lifts SD917 only when each row that applies is `watch` or `size`. It never lifts the rows of 0.8.2, never changes the class for the acceptance, and never lowers a class. When the field does not count, the message of rule 10 ends with ``; `implements: <id>` does not count: <cause>``. The cause is ``it names no decision with the status `accepted` in the base``, ``no approval of the intent holds it`` or ``it lifts only the rows `watch` and `size` ``.

### The keys

Rule 13: `[change] large-change` is an inline table `{ files = <n>, lines = <n> }`. Both keys are necessary, and each value is an integer from 1 to 1000000. Another form gives exit code 3 with the message ``` `change.large-change` must be `{ files = <n>, lines = <n> }`, with integers from 1 to 1000000 ```. `[change] watch-paths` is a list of globs with the rules and the messages of `high-risk-paths`. The checks read both keys from the configuration of the head.

### `classify`

Rule 14: `spec-dna classify [<slug>] [--base <rev>] [--json]` reads files and git only. It writes nothing, and it uses no model and no network. With a slug, it reads that change. With no slug, it reads each change of the diff, and the paths that no change holds. A change that the diff deletes gets the facts of the base tree, as SD917 reads them. The base is `--base`, else the base of the change checks. It runs in each profile. With the policy `none`, it prints the note of the other change commands and exits with 0. For the pin, it is a read command (`command_reads_pin`). Exit codes: 0 printed, also with a class below its proposal; 2 usage; 3 configuration, or a `--base` that is not a commit; 4 git; 5 no folder for the slug in the head. A finished change has no folder, so its slug gives 5 and the message ``no folder `<intent folder>/<slug>` for the change `<slug>`; a finished change has no proposal``. `classify` never exits with 1.

Rule 15: The text of `classify` has one block for each change:

```text
change <slug>: class <class>, proposal <proposal> (moment <moment>)
  <floor>: <reason>
  question: does an approved higher-risk design hold the contract of this change?
```

- `<class>` is `not set` for an intent with no valid `class`.
- A row that applies more than 3 times prints 3 lines and the line `and <n> more`.
- The last line is the question when the class is below the proposal and no `implements:` counts. It is ``implements: `<id>` holds the contract of this change`` when a value counts and each row that applies is `watch` or `size`. Else it is `the class is at or above the proposal`.
- A field `implements:` that does not count adds the line ``implements: `<id>` does not count: <cause>`` before the last line.
- The paths that no change holds give the block `diff: proposal <proposal> (moment code)` and its reasons, with no last line.
- With no change and no path in the diff, the text is `no change and no path in the diff`.
- Each note of the base comes first, as a line `note: <text>`.

Rule 16: `classify --json` prints one object: `{"version","base","changes","diff","notes"}`. `base` is the commit or `null`. Each item of `changes` is `{"slug","class","proposal","moment","below","implements","rows"}`. `class` is a string or `null`. `below` is true when the class (`routine` when not set) is below the proposal. `implements` is the id of a field that counts, else `null`. Each item of `rows` is `{"row","floor","text"}` with the fields of its row: `id` and `layer` for `layer-delta`; `id`, `layer` and `path` for `layer-diff`; `path` and `glob` for `path` and `watch`; `files`, `lines`, `max_files` and `max_lines` for `size`; `path` and `role` for `owner`. `rows` lists each row that applies, with no limit. `diff` is `{"proposal","moment","rows"}`, or `null` when each path belongs to a change. `notes` is a list of strings.

### `next` and `status`

Rule 17: Where SD917 is on (not in `lite`, and not off by a rule), `next` prints one note after its first 2 lines for a change whose class is below its proposal: ``note: class `routine` is below the proposal `higher-risk` (moment <moment>): <first reason>; raise the class, or name an accepted decision in `implements:` ``. The part ``, or name an accepted decision in `implements:` `` shows only when each row that applies is `watch` or `size`. The note has at most 300 bytes: a longer reason ends with `...` at the cut. The note shows no box, does not change the next task and never blocks a stage. There is no note when the class is at or above the proposal, or when a field `implements:` counts and each row that applies is `watch` or `size`.

Rule 18: Where SD917 is on, `next --json` has the field `proposal`: `{"class","proposal","moment","reasons","implements"}`, or `null` when the class is at or above the proposal or when no row applies. `reasons` holds the texts of at most 3 rows, in the order of the table. `implements` is the id of a field that counts and lifts each row that applies, else `null`. The field `notes` of `next --json` does not hold the note of rule 17. Where SD917 is off, `next --json` has no field `proposal`.

Rule 19: Where SD917 is on, the line of a change in `status` has the token `proposal <proposal>` after its class, when the class is below the proposal and the field `implements` of rule 18 is `null`. `status --json` has the field `proposal` of rule 18 for each change. Where SD917 is off, `status` has no token and no field.

### `init` and `upgrade`

Rule 20: `init` writes 2 keys in the table `[change]` of a new configuration of `standard` and `strict`: `large-change = { files = 100, lines = 10000 }` and `watch-paths = [<paths>]`, each with a comment. The list can be empty. The preview shows both lines. No question asks for them. `--non-interactive` writes the detected list. `--reconfigure` keeps the keys of the file and adds none. `lite` and `import` write neither key.

Rule 21: The detected list holds each path from the root of the repository that git tracks and that is one of these:

- A test gate: `pytest.ini`, `tox.ini`, `jest.config.*`, `vitest.config.*`, `playwright.config.*`, `.config/nextest.toml`, `phpunit.xml*`, `karma.conf.*`, `.mocharc.*`, `.pre-commit-config.yaml`, `.husky/pre-commit` and `lefthook.yml`. Also each file of `.github/workflows/` and `.gitlab-ci.yml` with a line that runs the tests by the rules of `docs/init.md`, "A hook that runs the tests", after an optional list mark `-` and an optional key `run:` or `script:`.
- A rule file: `AGENTS.md`, `CLAUDE.md`, `CONTRIBUTING.md`, `CODEOWNERS`, `.github/CODEOWNERS`, `_typos.toml`, `typos.toml` and `.typos.toml`.

The list is sorted. A file in a subfolder, `pyproject.toml` and `package.json` are not in it.

Rule 22: The answers keys `change-large-change` (an inline table `{ files, lines }` with the rules of rule 13) and `change-watch-paths` (a list of globs) replace the detected values. A bad value gives exit code 2 with a message that names the key. In `lite`, `init` writes neither key, also with an answers key, and it prints the line ``note: the answers keys `change-large-change` and `change-watch-paths` have no effect in `lite`; SD917 is off`` for each run whose answers file has one of them.

Rule 23: `upgrade` adds no key. For a project of `standard` or `strict` with a policy other than `none`, it prints one line ``note: <n> files of test gates and rules match no glob of `[change] watch-paths` or `high-risk-paths`: <paths>; list them in `watch-paths` to get a proposal for a change that edits them (docs/config.md#the-table-change)``. The files are the list of rule 21. The line names at most 8 paths, then `and <n> more`. With no such file, there is no line. A project of `lite` gets no line.

### `lite` and the tests

Rule 24: In `lite`, no output of an existing command changes: SD917 is off, `next` and `status` print no note, no token and no field `proposal`, `init` writes no key, and `upgrade` prints no new line. 3 outputs change in each profile, also in `lite`: the help text of `spec-dna --help` names `classify`, the error of an unknown answers key lists the 2 new keys, and `check` reads the field `implements:` of an intent (rule 11). `classify` exists in `lite`, and it prints only when a person runs it.

Rule 25: The history test reads `tests/fixtures/classify/history.json`: the 61 finished changes of this repository with a diff, from 2026-11-16 to 2026-12-05, 41 `higher-risk` and 20 `routine`. Each row holds the slug, the class, the paths of the diff, the items of `Files`, the count of files and the count of lines (`null` for 2 rows). The test runs the pure table with the facts of the file and holds these counts (under-proposal, over-proposal, match):

- No key: 41, 0, 20.
- `large-change = { files = 100, lines = 10000 }`: 36, 4, 21.
- `high-risk-paths` = the contract files of `.claude/agents/ownership.md` (the 41 globs of the data file): on the paths of the diff only, 0, 19, 42. With the items of `Files` too, as the row `path` reads them: 0, 20, 41.
- `large-change` as above, and `watch-paths = ["AGENTS.md", "CLAUDE.md", "CONTRIBUTING.md", "_typos.toml", ".markdownlint-cli2.yaml", ".pre-commit-config.yaml", ".github/workflows/build.yml"]`: on the paths of the diff only, 30, 4, 27. With the items of `Files` too, by rule 6: 29, 5, 27.

The data has no text of a file, so each path of the diff counts in the history test. The test guards against a regression. It does not prove that the table is general.

## Interfaces

- None: no interface document describes these commands. The docs pages below hold the contracts of the change.

### The contracts

- `docs/commands.md`: the command `classify` (help, text, `--json`, exit codes, the binary of the pin), the note and the field `proposal` of `next`, the token and the field `proposal` of `status`, and the note of `upgrade`.
- `docs/diagnostics.md`: SD917, and SD101 and SD901 for `implements`.
- `docs/config.md` and `schema/spec-dna.schema.json`: the keys `large-change` and `watch-paths`.
- `docs/types.md`: the field `implements` of an intent.
- `docs/init.md` and `docs/profiles.md`: the 2 keys of `init` and the answers keys `change-large-change` and `change-watch-paths`.
- No hash, id, cache format or parser version changes: the parser keeps the whole front matter, so `PARSER_VERSION` stays 18. No new dependency.

## Decisions

- [[adr/0040-the-class-floor-and-classify]]

## Concerns

- [x] ADR 0040 contradicts itself in one case: a spec with delta lines and no plan. Its moment `none` ("no plan and no code path", "No fact exists") meets a delta line, and the ADR also keeps each fact of the 3 rows of 0.8.2, which read delta lines with no plan. Rule 7 keeps the moments of the ADR and the facts of 0.8.2, so the output can show the moment `none` with a reason of the row `layer-delta`. The owner decides if the ADR needs a new text. No amendment in this change.
- [x] ADR 0040 says that `AGENTS.md`, `CLAUDE.md`, `.claude/settings.json` and a hook file count only when their text changes, and that a file that `init` writes whole does not count. Rule 6 follows it: an item of `Files` cannot show a text, so an item of these files does not count. `is_tool_file` is wider than the ADR (its prefix rule takes `schema/spec-dna.schema.json`), so rule 6 does not use it.
- [x] The design gives 0 under-proposals and 19 over-proposals for the contract files as `high-risk-paths`, on the paths of the diff. The row `path` also reads `Files`, and `readme-and-examples` has `CONTRIBUTING.md` in `Files` only, so the row gives 20. Resolved by rule 25: both counts.
- [x] The design gives 27 under-proposals and 5 over-proposals for the defaults with `Files`. Rule 6 does not count the items `AGENTS.md` of 3 `higher-risk` changes, so the count is 29 and 5. `init` detects only the 3 files of `typos` as lint files (`TYPOS_FILES`), so the list that `init` writes for this repository has no `.markdownlint-cli2.yaml`, and it gives 30 and 5. Resolved by rule 25, and the report of task t13 gives each count.
- [x] D122 says "each tracked file of these names". At any depth, that takes fixtures, such as `tests/fixtures/runners/*/project/jest.config.js` here. Rule 21 reads the paths from the root, as the table of D122 names them (`.config/nextest.toml`, `.github/CODEOWNERS`). ADR 0040 says only "that exist". The owner confirms this reading of Q10 at the approval of this spec.
- [x] D120 gives the class of the intent as the proposal at the moment `none`, and ADR 0040 gives `routine`. Resolved by rule 1, which follows the ADR.
- [x] Q8 does not name the tree in which the decision is `accepted`, and a branch can edit that status. Resolved by rule 12: the base tree.
- [x] D122 does not say what an answers key does in `lite`. Resolved by rule 22.
- [x] The note of rule 23 shows at almost each upgrade of `standard` and `strict`, because most projects have `AGENTS.md` or `CLAUDE.md` and no `watch-paths`. This follows D122. The owner can ask for a narrower note at the approval of this spec.

## Open questions

- [x] None.
