# `spec-dna init`

This page lets you look up what `spec-dna init` detects, the questions that it asks (at most 14) and the files that it writes. Read it before you adopt spec-dna in a repository, or when you change the setup of one. With a terminal, `init` shows a preview and writes only after a confirmation. Without a terminal, it writes at once.

`init` never edits a document. In an instruction file (`AGENTS.md`, `CLAUDE.md`), it changes only its own generated lines: the spec-dna line, and the model-team line of the [Claude Code harness](harness.md). Each generated line carries the version of the generator and a hash of its text, so `check` finds a manual edit.

The spec-dna line has 400 bytes or fewer, with its marker. The profile gives its text ([ADR 0046](adr/0046-search-with-no-target.md)). In `standard` and `strict`, it names these items:

- 2-3 searches at the start of each task or question (`spec-dna context --query "<2-4 words>"`)
- `spec-dna show <id>` before an answer on the subject of a rule marked `not the text` ([ADR 0053](adr/0053-rules-that-match-a-query.md))
- `spec-dna context <files>` before an edit, and `spec-dna check` before a commit
- the command `spec-dna skill show <name>`, which prints the text of a skill. The line does not name the 5 disciplines: `spec-dna skill list` names them, and the adapter skill keeps their rules.
- the approval rule in a short form: approval commits only on the owner's word in the chat. Each skill has the whole sentence ([agents.md](agents.md))

In `lite`, the line has no search. It names `spec-dna context` and `spec-dna check`, the 5 rules of the disciplines, the command and the approval rule.

The skill description and step 1 of the skill `spec-dna` also differ: in `standard` and `strict`, they name the search, also for a question. Step 1 of the skill also tells the agent to read a rule or top file with the line `not the text` by `spec-dna show <id>`. `init` and `upgrade` write the texts of the profile, and `check` compares with them (SD502). After a change of the profile, run `init` to write them again.

`init` prints the bytes that the adapters add to each request, so you see the cost of the line and of the skill description.

```sh
spec-dna init                   # interactive on a terminal
spec-dna init --dry-run         # the preview only
spec-dna init --non-interactive # the detected defaults
spec-dna init --answers a.toml  # the answers of a file
spec-dna init --reconfigure     # the questions again, with the current values as defaults
# the approver of the branch rule; the flag can repeat
spec-dna init --approver you@example.test
```

Without a terminal (for example, when an agent runs `init`), `init` uses the detected defaults, as `--non-interactive` does. If `spec-dna.toml` exists and you do not set `--reconfigure`, `init` updates the agent adapters, as in 0.1. If the file has a `[harness]` table, it also updates the harness files ([Upgrade](#upgrade)). `spec-dna upgrade` writes the same files when it moves the pin.

`init` and `init --reconfigure` do not run if the pin in `spec-dna.toml` is a different version. They stop with exit code 3 and write nothing. For a pin from 0.4.0 up to the version of the binary, the message names `spec-dna upgrade`. For a 0.5 project, run `spec-dna upgrade` first ([upgrade guide](guides/upgrade-0.5.md)).

## Detection

`init` reads the file list of git (tracked files and untracked files that git does not ignore) and the Markdown files. It finds these facts:

| Fact | How |
| --- | --- |
| Greenfield or brownfield | A repository is brownfield if it has documents to map or 20 files or more |
| Document roots | The highest directories that are mostly Markdown, or that have a documentation name (`docs`, `doc`, `documentation`, `wiki`, `handbook`) |
| Types of roots | The name of the directory. See [Types of roots](#types-of-roots) |
| Size | The number of documents in the detected roots. Fewer than 30 documents, also in a new project, give the `small` graph. 30 documents or more give the `default` graph |
| Areas | The folder names under the roots that hold requirements, or the folders of the apps. The list "Areas" below the table gives the rules. |
| Id patterns | The names of the files. See [Id patterns](#id-patterns) |
| Types of numbered directories | The files of the directory. See [Types of numbered directories](#types-of-numbered-directories) |
| Requirement keys | Bold keys at the start of list items, such as `- **R-12** text`. They give `legacy-keys = ["R-{n}"]`. If some keys have a letter suffix, the pattern is `R-{n}*` |
| Statuses | The status words in the front matter of each root. A word that the type does not allow gets a `status-map` entry. For example, `shipped` and `implemented` map to `active`, and `approved` maps to `accepted` for a decision. An unknown word maps to the default status of the root |
| Heading languages and aliases | The scripts of the headings. Known translations of `Decision Outcome` and `Amendments` in decisions (for example `Entscheidung`, `Decisión`, `Nachtrag`) become `required-sections` and `amendment-sections` |
| Exclusions | Vendored directories (`vendor`, `node_modules`, `third_party`) and generated directories (`dist`, `build`, `generated`). Files that say that a generator wrote them. Sibling directories with a vendor prefix (`vendor-*`, `external-*`). The files of a decision root that are not decisions (a README without an outcome, `*-implementation-plan.md`) |
| Large reference directories | A directory with 100 Markdown files or more, or 1,000,000 characters or more, and with no typed directory in it. It becomes a `research` root |
| Required sections | If most documents of a type in a root do not have the required sections, the root removes the requirement |
| Budgets | The documents over the hard budget, at 3 levels |
| Stack and apps | Manifests such as `Cargo.toml`, `package.json`, `go.mod` and `pyproject.toml`, down to depth 3 |
| Tests | The test globs that match files, for `covers:` tags |
| Agent files | `AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `.claude/skills`, `.cursor/rules` and other agent files |
| CI and hooks | `.github/workflows`, `.gitlab-ci.yml` and other CI files; pre-commit, husky and lefthook |
| Default branch | `origin/HEAD`. If it is absent, a local `main` or `master`. If both are absent, the current branch |
| Harness defaults (Claude Code adapter) | The current `.claude/settings.json`, the `*.ipynb` files of git and the files in `.claude/agents`. The list "Harness defaults" below the table gives the rules. |

**Areas.** `init` takes the area names as follows:

- It takes the top folders of the roots that hold requirements, with the most documents first.
- If they give fewer than 2 names, it takes the folders of the apps (the directories of the manifests).
- It proposes at most 8 names, and only if there are 2 or more.
- A name is one visible folder name.
- Archive, template, image and vendored folders are no areas.
- If 2 folders differ only in case, `init` proposes one name (the most documents, then the name). The preview has a note that names the other folder, because the reader of `spec-dna.toml` rejects such a pair.

**Harness defaults.**

- The `model` of a current `.claude/settings.json` becomes the main model. `init` sets no model from `advisorModel`: the role ended in 0.11.0. A project that has a configuration gets the key removed when its value is the one that 0.10.4 wrote, and a `kept` line when it is not ([harness.md](harness.md#generated-files), [ADR 0062](adr/0062-the-advisor-role-leaves-the-product.md)).
- `init` adds `NotebookEdit` to `deny` if git tracks no `*.ipynb` file.
- A file in `.claude/agents` that is not generated and has the name of a role file makes that role `none`. The name is the `name` of the front matter, or the file name.

Detection skips vendored, generated and test fixture directories (`fixtures`, `testdata`, `__snapshots__`, `golden`). In a root `.`, it excludes the root files of the repository (such as `README.md`, `AGENTS.md`, `CLAUDE.md` and `CHANGELOG.md`). In a root that holds `.claude/skills`, it excludes the generated skill `spec-dna/`. Detection only reads files. It does not use the network.

### Types of roots

The name of a directory gives the type of the root:

- `adr`, `adrs` and `decisions` give `decision`.
- `specs` and `requirements` give `requirements`.
- `contracts` and `interfaces` give `interface`.
- `guides`, `guidelines`, `runbooks` and `playbooks` give `procedure`.
- `incidents`, `incident`, `postmortems` and `postmortem` give `incident`.
- `invariants` and `principles` give `rule`.
- `rfcs`, `proposals`, `changes`, `tasks`, `plans` and `enhancements` give `research`.
- `research`, `references`, `meetings` and `archive` give `research`.

`init` never proposes the types `intent`, `spec` and `plan`, because they are valid only as `intent/<slug>/intent.md`. A flat folder of proposals or changes (`rfcs`, `proposals`, `changes`, `tasks`, `plans`, `enhancements`) and the prefixes `RFC`, `RFD`, `KEP` and `PEP` give `research`. The preview then says: to start an open proposal, run `spec-dna new intent <slug>`.

A root needs a layer that has its type: the type of a root of one type, or the `default-type` of a mixed root. The `small` graph has no layer for `interface`, `procedure` and `research`. For each such type, `init` adds the layer to the graph that it writes. The reasons are in [ADR 0052](adr/0052-the-layers-that-init-adds.md). If the answers drop each root, the project gets the root of a new project.

The added layer has these rules:

- It is the layer of the default graph for its type (`interfaces`, `procedures`, `research`), with its `keep`, `context` and limits.
- Its `moves-to` and `linked-from` lists name only the layers that the written graph has.
- If the default graph names the added layer in the `moves-to` or `linked-from` list of a written layer, that written layer names it too. Thus `intent` moves to `interfaces` and `procedures` when `init` adds them, `incidents` has them in its `linked-from` list, and `research` has `context = "on-request"`.
- The root stays as detected, so `spec-dna check --all` gives no SD303 for it.
- The preview and the output of `init` give one note that names each added layer and its root.
- A file that has the key `types` gets the new types in that list, as `layer add` does, and the note says so.
- The `interfaces` layer is also a default of `high-risk-layers`, as in the `default` graph.
- Edit or remove the table in `spec-dna.toml` if you do not want the layer.

`custom` adds no layer and changes no root. A tree that is past `init` can have a mixed root with no `default-type`, and a folder inside it that has a type but gets no type from its place. For this case, `init` prints a note with the exact commands. `init` does so with a `spec-dna.toml`, also with `--reconfigure`. A type is in one layer at most, and a layer has one `dir`. So the note gives, for the first type that needs a fix, 2 lines. Run them in the directory of `spec-dna.toml`. A type needs a fix if no layer has it:

1. `spec-dna layer add <name> --types <type> ...`. For example: `spec-dna layer add research --types research --context on-request --moves-to decisions,requirements --linked-from decisions,requirements`.
2. One `printf '...' >> spec-dna.toml` that appends a `[[roots]]` table for each folder of the type, with the `type` and the `status` that `init` gives to the root of a new project. For example: `printf '\n[[roots]]\npath = "docs/runbooks"\ntype = "procedure"\nstatus = "active"\n' >> spec-dna.toml`.

- The layer is the same table as the layer that `init` adds for a new tree, with no key `dir`. The root gives the type to its documents, and its `status` gives the status. Thus `spec-dna check --all` gives no SD303 and no SD304 for the plain documents of the folder.
- The layer names only the layers that the file has. For `interfaces` and `procedures`, it adds `--moved-from intent`.
- `layer add` has no option for the `linked-from` list of another layer, so the note also names the edges that you add by hand, such as `interfaces` in the `linked-from` list of `incidents`.
- A folder whose path has a character other than a letter, a digit, `.`, `_`, `-` or `/` gets no `printf`. The note names it, and you add its `[[roots]]` table by hand.
- A new root changes the hook of the harness (`--intent <root>/intent`). Run `spec-dna init` after the commands, and commit the files that it changes. Without this step, `spec-dna check --all` gives SD502.
- If folders of other types need the same, the note gives their number. Run `spec-dna init` again, and it gives the commands of the next type.
- If a layer has the type already, the note stays away: that case is not in this rule.
- `init` changes no file for it.

This rule also applies to a top-level directory, such as `rfcs/`. The names `incident` and `postmortem` are also common names of code directories. They give a type only inside a documentation tree, or to a directory that is mostly Markdown. Agent directories (`.claude/skills`, `.claude/agents`, `.cursor/rules`) give `procedure`. A root becomes mixed if the front matter of its documents names another type.

### Id patterns

- File names such as `ADR-012-cache.md` give `legacy-ids = ["ADR-{n}"]`. A directory of such files becomes a root.
- Decision files such as `0001-use-postgres.md` (adr-tools, for example in `doc/adr`) give `{ alias = "ADR-{n}", file = "{n}-*" }`. These conditions apply:
  - each number of the root is unique;
  - no file of the root starts with a date;
  - no other root makes the same alias.
- Files with a number and no prefix make a root only for decisions.

### Types of numbered directories

The files of the directory give its type. `init` examines these facts in this order:

1. The prefix: `ADR` gives `decision`, `RFC` gives `research` and `INC` gives `incident`.
2. The front matter `type` of most files.
3. The content of most files:
    - `Decision`, or `Context` and `Consequences`, gives `decision`.
    - `Root cause` as a heading or a table field, or `Timeline` and `Impact`, gives `incident`.
    - `Steps` gives `procedure`.
    - Requirements with a BCP 14 keyword give `requirements`.

If the files show no type, the type is the type of the root that contains the folder, if that root has a type. In a mixed root, the type is `research`. A mixed documentation tree takes the type of its numbered files only if it has no other documents.

## Questions

`init` asks the questions in this order. It skips a question that does not apply.

Questions 12, 13 and 14 configure the Claude Code adapter: the [harness](harness.md) and the [evals](evals.md). They write files for Claude Code only. For another agent, answer `none` to question 12. Then `init` does not ask the questions 13 and 14. To give another agent the skills, add the value `agents-skills` to question 10 ([The copies in `.agents/skills/`](#the-copies-in-agentsskills)).

Question 5 has 2 prompts: the gate and the approvers. Question 12 has 2 prompts: the level and the parts.

| # | Question | Default |
| --- | --- | --- |
| 1 | The profile: `lite`, `standard` or `strict` ([profiles.md](profiles.md)). In a new project, the answer also sets the defaults of the questions 4, 5, 12, 13 and 14 ([The preset of a profile](#the-preset-of-a-profile)) | `standard` |
| 2 | The layer graph: `small`, `default` or `custom`. The question shows the number of documents and the types that the small graph has no layer for (`init` adds a layer for each such type that a root needs). `custom` keeps the `[layers]` tables of the current `spec-dna.toml`, so it is only for `--reconfigure` | By the number of documents: fewer than 30 gives `small`, 30 or more gives `default`. In `--reconfigure`, `custom` |
| 3 | The areas of `requirements/`: folder names, or `none` for one folder. The question shows the detected areas | The detected areas, at most 8. `none` if fewer than 2 are detected |
| 4 | The change policy: `three-class`, `two-class` or `none` ([config.md](config.md#the-table-change)) | `three-class` in a new project, and `two-class` for `lite`. In `--reconfigure`, the current policy; `none` for a file with no `[change]` table |
| 5 | The gate: `block`, `warn` or `off`. It sets the severity of SD910. Then the approvers: the e-mails whose approval commits count, or `none` ([The approvers](#the-approvers)). `init` does not ask the question if the policy is `none`, and it does not ask the approvers for the profile `strict` | `block` in a new project, and `warn` for `lite`. In `--reconfigure`, the current gate. For the approvers, see [The approvers](#the-approvers) |
| 6 | The evidence policy (`profile`, `off`, `warning`, `error`) and the link style (`covers`, `verified-by`, `both`) | `profile, both` |
| 7 | The language of normative text, as a BCP 47 tag, and the heading aliases: `en; outcome: Entscheidung; amendments: Nachtrag` | The detected language and aliases. `en` if detection finds none |
| 8 | The mapping of each detected root: press Enter to accept it, enter `drop` to drop it, or edit it. An edit has the form `type=requirements status=active exclude=a/**,b.md` | Accept |
| 9 | The budget level: `default`, `relaxed` (2 times), `tight` (half) or `off`. The question shows the number of documents over the hard budget at each level. The level also scales `[budgets.area]` ([The preset of a profile](#the-preset-of-a-profile)) | `default` |
| 10 | The agent adapters: `agents-md`, `claude-md`, `skill`, `agents-skills` or `none`. The list "Question 10" below the table gives what each value writes ([The copies in `.agents/skills/`](#the-copies-in-agentsskills)). | In `standard` and `strict`: `agents-md`, `claude-md` and `skill`. In `lite`: `claude-md` and `skill`, and `agents-md` when `AGENTS.md` exists or `CLAUDE.md` does not exist. No profile has `agents-skills` in the default. In `--reconfigure`, the default of `lite`, and `agents-skills` when the file has `agents-skills = true` |
| 11 | The CI step (`github`, `gitlab`, `none`), the hook (`pre-commit`, `husky`, `lefthook`, `none`) and the base branch | The detected CI system, hook framework and default branch |
| 12 | The Claude Code harness: `none`, `lean` or `full` ([harness.md](harness.md)). Then the parts, as words `skills=<names or none>`, `review-md=<true or false>` and `protect-tests=<fix-branches, always or off>`, in any order. A word that you omit keeps its default. The list "Question 12" below the table gives more details | `lean`. In `--reconfigure`, the current level; for a configuration with no `[harness]` table, `lean`. For the parts, see [Parts of the harness](#parts-of-the-harness) |
| 13 | The models: `role=model[:effort]` words, such as `verifier=sonnet:medium`. `none` disables a role. The word `advisor=none` of an old answer file has no effect, also with a suffix such as `/opus:high`, and another `advisor` word is an error. `init` does not ask the question if the level is `none` | `orchestrator=opus:xhigh verifier=opus:high researcher=haiku:high helper=haiku` (in `--reconfigure`, the current values), and `acceptor=opus:high` in `standard` and `strict` when the skills have `review`. The list "Question 13" below the table gives more rules |
| 14 | The evals: `none` or `skeleton` ([Evals](#evals)). The question says what `skeleton` writes. `init` does not ask it for the harness level `none`. The answer is then `none` in a new project, and the current state in `--reconfigure` | `skeleton` in a new project, `none` for the profile `lite`, and `none` for the level `none`. In `--reconfigure`, `skeleton` if the file has the table `[evals]`, else `none`, also for the level `none` |

The numbers are the numbers of the question in the `--json` output.

**Question 10.** The values write these items:

- `agents-md` writes the line into `AGENTS.md`, which Codex, Cursor and many other agents read.
- `claude-md` writes it into `CLAUDE.md`, which Claude Code reads.
- `skill` writes the skill for Claude Code.
- `agents-skills` writes the copies of the skills into `.agents/skills/`, which Codex and Gemini CLI read. The prompt of `lite` has no `agents-skills`.

**Question 12.** The question says what each level installs, and that the files are for Claude Code.

**Question 13.**

- The answer for `acceptor` changes the model and the effort.
- The role `advisor` ended in 0.11.0, so the question has no word for it. A word `advisor=none` of an old answer file has no effect, with or without a suffix `/agent` or `:effort`. Another `advisor` word is a usage error (exit code 2) with the message "the role `advisor` ended in 0.11.0, because Claude Code turns the advisor feature off on 2027-01-05; remove the word".
- For `full`, the default also has `implementer=sonnet:high code-simplifier=sonnet:high`.
- The words `reviewer=` and `spec-writer=` of spec-dna 0.5 give exit code 3: the role `reviewer` is now `verifier`, and the role `spec-writer` ended.
- The detected value replaces the main model.

Question 2 writes the tables `[layers.<name>]` of the graph. The layers give the types of the project, so `init` writes no `types` key. Question 3 writes `areas = [...]`, if the answer has a name. `init` never proposes a group: add a `[groups]` table manually.

Questions 4 and 5 write the table `[change]` with these 6 keys: `policy`, `gate`, `high-risk-layers`, `high-risk-paths` (`[]`), `shared-paths` and `max-fanout` (`8`). They also write the 2 keys of the approval, below. The default of `high-risk-layers` is `["interfaces", "rules"]`, without the layers that the chosen graph does not have. The `small` graph has no `interfaces` layer, so it gives `["rules"]`. A new project gets the table. A new configuration of `standard` and `strict` has 2 more keys, `large-change` and `watch-paths` ([The keys of the class floor](#the-keys-of-the-class-floor)).

`shared-paths` lists the documents that each change can edit, so SD913 does not report them. No question asks for it. For a new project, `init` writes these paths into it:

- the top file of each layer that has the type `roadmap` or `questions`, as `spec-dna new` writes it
- each Markdown file whose name is `roadmap`, `questions` or `open-questions`, in lowercase and without `.md`

The list is sorted and has no repeated path. The graphs `small` and `default` give `["docs/questions.md", "docs/roadmap.md"]`.

The table also has the keys `approval` and `approvers` (see [Approval in the branch](config.md#approval-in-the-branch)). The second prompt of question 5 asks for them, as [The approvers](#the-approvers) says.

### The keys of the class floor

In a new configuration of `standard` and `strict` with a policy other than `none`, `init` writes 2 more keys in the table `[change]`. Each key has a comment:

```toml
large-change = { files = 100, lines = 10000 }  # a diff with more files or more lines gets a higher-risk proposal (ADR 0040)
watch-paths = ["**/AGENTS.md", "CONTRIBUTING.md"]  # test gates and rule files: a change that edits one gets a higher-risk proposal (ADR 0040)
```

The keys enable the rows `size` and `watch` of the class floor ([config.md](config.md#the-class-floor)). No question asks for them, and the preview shows both lines.

The list `watch-paths` can be empty. `--non-interactive` writes the detected list as globs. `lite` writes neither key. With `--reconfigure`, `init` keeps the keys that the file has, and it adds none. One exception: if the configuration has the table `[system]` ([config.md](config.md#the-table-system)), `init --reconfigure` adds the glob `<model>/**` at the end of `watch-paths`, or writes `watch-paths = ["<model>/**"]` if the key is absent. It adds nothing when a glob of the list matches a nested source of the model folder, such as `docs/system/x/y.c4`, and it never removes a glob or changes the order. `lite` and the policy `none` get no glob. The yes of the [system model](#the-system-model) adds the same glob after the detected globs of a new project. An answers key sets a key also with `--reconfigure` ([Answers file](#answers-file)).

The detected list holds each path that git tracks and that is one of these:

- A runner configuration, at the root or in a folder, such as `packages/web/jest.config.ts`: `pytest.ini`, `tox.ini`, `jest.config.*`, `vitest.config.*`, `playwright.config.*`, `.config/nextest.toml`, `phpunit.xml*`, `karma.conf.*` and `.mocharc.*`.
- A hook file, at the root only: `.pre-commit-config.yaml`, `.husky/pre-commit` and `lefthook.yml`.
- A CI file that runs the tests: each file directly in `.github/workflows/`, and `.gitlab-ci.yml`, when it has a line that runs the tests. The rules of [A hook that runs the tests](#a-hook-that-runs-the-tests) select the command. The line can start with a list mark `-` and with the key `run:` or `script:`. A line of another key, such as `name: Run pytest`, does not count.
- A rule file for agents, at the root or in a folder: `AGENTS.md`, `CLAUDE.md` and `GEMINI.md`. At the root only: `.cursorrules`, `.windsurfrules`, `.clinerules` and `.github/copilot-instructions.md`.
- A rule folder of an agent tool, at the root, as one glob: `.claude/rules/**`, `.cursor/rules/**`, `.windsurf/rules/**`, `.github/instructions/**` and `.clinerules/**`. A folder gives its glob when it holds a tracked file.
- Another rule file, at the root only: `CONTRIBUTING.md`, `CODEOWNERS`, `.github/CODEOWNERS`, `_typos.toml`, `typos.toml` and `.typos.toml`.

`init` writes each path of this list as the note of `upgrade` proposes it. A runner configuration, and `AGENTS.md`, `CLAUDE.md` and `GEMINI.md`, give `**/<file name>`, so `packages/web/jest.config.ts` and `jest.config.ts` give one glob, `**/jest.config.ts`. The file `.config/nextest.toml` gives `**/.config/nextest.toml`. Each other item stays as it is: a hook file, a CI file, a rule folder glob and the other rule files. `init` writes each text once.

A glob also matches such a file in a folder that the search skips. Thus in `strict`, a change that edits a vendored `AGENTS.md` can get an error of SD917 that a literal path did not give.

The detected list is sorted by path, and `init` writes the globs in the order of the first file of each text. A path under a folder of vendored, generated or fixture files does not count in the detection. Such folders are `node_modules`, `vendor`, `dist`, `build`, `fixtures` and `testdata`. Thus `tests/fixtures/x/jest.config.js` is not in the list.

A runner configuration or a rule file for agents in a hidden folder does not count either, so `.foo/AGENTS.md` is not in the list. The exceptions are the hidden folders `.claude`, `.cursor` and `.windsurf` at the root, the folder `.config` of `nextest.toml`, and the paths that this list names. `pyproject.toml` and `package.json` are not in it either.

`init` writes the list only in a new configuration. A project that has a configuration sets `watch-paths` by hand. `init --reconfigure` and `upgrade` add no key. List in the key each kind of file whose edit must raise the class of a change:

- runner configurations
- a task file that runs the tests, such as a `Makefile`, which the detection does not find
- CI files
- rule files and rule folders

For a project of `standard` or `strict`, `upgrade` prints a note that names the paths of the detected list that no glob matches. It also names a glob of a rule folder ([upgrade](commands.md#upgrade)).

### The preset of a profile

The answer to question 1 sets the defaults of a new project. The answers to the other questions replace them. [profiles.md](profiles.md#what-init-writes-for-each-profile) gives the table of the keys. In short:

- `lite` asks for `two-class` and `warn`. Its default of question 10 is the default of 0.8.2. It writes no `REVIEW.md`, `protect-tests = "off"`, `subagent-card = false`, `fix-limit = 0`, no `[evals]` table, and no starter file. Its skills are `brainstorm`, `write-plan` and `finish`, each one only if it is on by default.
- `standard` asks for `three-class` and `block`. It writes `AGENTS.md` by default, also next to a `CLAUDE.md`. It writes `REVIEW.md`, `protect-tests = "fix-branches"`, `subagent-card = true`, `fix-limit = 3`, and the starter files of the evals. Its skills are the skills that are on by default.
- `strict` is as `standard`, with `approval = "base"`, `protect-approvals = true` and `[change] invariants = true` ([config.md](config.md#the-acceptance-record)). `init` writes no eval pack for it: the pack has 62 evals and 932 files. With the answer `skeleton`, the preview and the result print a note that names `spec-dna eval pack` and the folder `<dir>/pack/`. With `--json`, the note is an item of `notes`.
- `standard` and `strict` write the table `[budgets.area]`, and `lite` writes none. The budget level of question 9 scales the 2 values ([profiles.md](profiles.md#what-init-writes-for-each-profile)).
- The level `full` of question 12 proposes the 11 skills, for each profile. The profile `lite` writes no agent file `acceptor.md` and no entry `acceptor` at any level ([harness.md](harness.md#roles)): the acceptance is off there. Its skill texts are the texts of 0.7.1 ([harness.md](harness.md#the-workflow-pack-and-reviewmd)).

A skill is on by default when `spec-dna skill list` says so ([ADR 0023](adr/0023-default-skills-from-the-release-table.md)). The rule reads the 7 skills of the design (D2), the verdict of each skill in the table of the release, and one constant.

With the constant `true`, a skill is on only with the verdict `on`. With `false`, a skill of the 7 stays on unless its verdict is `off`. A skill outside the 7 is on only with the verdict `on`. The constant is `false`, so `execute`, `verify` and `debug` are off by default and the 8 other skills are on. `init` never reads a table of the project for this: the default is the same in each project of a release.

The role `advisor` ended in 0.11.0 ([ADR 0062](adr/0062-the-advisor-role-leaves-the-product.md)), so no profile has an advisor. `init` writes no entry `advisor`, no `advisorModel`, no `fallback-advisor.md` and no sentence on the advisor in a generated file ([config.md](config.md#the-entry-advisor)).

`init` writes the keys `subagent-card` and `fix-limit` of [the 3 hooks](harness.md#spec-dna-hook-subagent-card) only when no `spec-dna.toml` exists and the level is not `none`. No question and no answers key sets them: edit the file to change them. `init --reconfigure` and `upgrade` keep the keys of the file, and add none, also for a new harness. So a project of 0.8.0 gets no new hook until a person adds the keys.

### A project with agent files of its own

A project has [agent files of its own](harness.md#agent-files-of-the-project) when `.claude/agents/` has a file `<name>.md` with a front matter `name` and no harness marker. `init` reads the files on the disk, also a file that git does not track yet. Such a team can have status words and commit rules of its own. With the card and the return states of spec-dna, its agents would get 2 sets of rules. For a new configuration, `init` then writes these keys:

- `subagent-card = false`, so the hooks `subagent-card` and `return-state` are off.
- `return-states = []`, so no text of the harness names a state. Step 3 of the skill `execute` tells the main session to act by the rules of the agent file. The message of `fix-limit` has no sentence on a state.
- `card-agents = ["spec-dna"]`, as for each new configuration. A project that turns the card on later gives the card to the agents of spec-dna only.

`init` never edits the agent file of the project, and it never replaces it. To use your own words, set `return-states` to the 4 lines of your team ([harness.md](harness.md#return-states)). To use the 4 lines of 0.8.1, write them in the key. With no key, `upgrade` adds `[]` again. To enable the card, set `subagent-card = true`.

`init --reconfigure` keeps the keys of the file and adds none. Thus a project of 0.8.1 with agent files of its own gets the 2 lines from `upgrade` only ([Upgrade](#upgrade)).

`init` with no `--reconfigure` on a project that has a `spec-dna.toml` applies no preset, and `upgrade` applies none. With `--reconfigure`, a harness is new if the file has no `[harness]` table or has the level `none`.

`--reconfigure` keeps the current values and applies no preset. A part that the file does not set gets the default of the profile of the file.

If the answer to question 1 differs from the file, `init` changes the severities. For `strict`, it also sets these keys of ADR 0018:

- `approval = "base"`, also when the file has `branch`, because `strict` reads the approvals of the base only. The list `approvers` stays in the file, and a note says so.
- `protect-approvals = true`, only in a file that has no such key.

`init` prints this note: "the profile `<p>` sets other defaults only for a new project; answer questions 4, 5, 12, 13 and 14 to change them".

### The approvers

`approvers` lists the e-mails of the persons whose approval commits count. `init` never writes the address of an agent or a bot, because an agent can commit with it. The list of these addresses is in the binary: `noreply@anthropic.com`, and each address that ends with `[bot]@users.noreply.github.com`. The hidden address of a person, such as `1234+name@users.noreply.github.com`, is not on the list.

`init` takes the approvers from the first of these sources that gives a list:

1. `--approver <e-mail>`. The flag can repeat, and `--approver=<e-mail>` is the same.
2. The answers key `approvers`, an array of strings. `[]` means no approvers.
3. The answer to the second prompt of question 5: e-mails with commas, or `none`. The default is the list of the next sources.
4. For `--reconfigure` of a file that has the key `approval`: the current list.
5. `git config user.email`, if it is set and it is not the address of an agent or a bot.

An item of the sources 1 to 3 must have an `@` and no `*`. If it is the address of an agent or a bot, `init` stops with exit code 2 and writes nothing. The prompt runs for `lite` and `standard`, and only when the policy is not `none`. Without a terminal, `init` acts as `--non-interactive`: it asks nothing.

| Profile | A list from the sources 1 to 5 | No list |
| --- | --- | --- |
| `lite`, `standard` | `approval = "branch"` and `approvers = [<the list>]` | `approval = "base"`, no `approvers`, and a note |
| `strict` | `approval = "base"`. A list from a source 1 to 3 is not written, and a note says so | `approval = "base"` |

The note for no list says why. If the e-mail of git is the address of an agent or a bot, the note names it and gives the command `spec-dna init --reconfigure --approver <your e-mail>`. If git has no e-mail, the note names the 2 keys. `strict` reads the approvals of the base only, so `init` never writes `branch` for it. An empty `approvers` with `approval = "branch"` is an error, so `init` never writes that pair.

With `--reconfigure`, a file that has the key `approval` keeps `approval` and `approvers`, except that `strict` writes `base`. A list from a source 1 to 3 replaces `approvers` and sets `approval = "branch"`, but not for `strict`. A kept list with an agent address gives a note, and `check` gives SD926. A file with no `approval` key, such as a file of 0.6, gets the keys of its profile. `--approver` with a `spec-dna.toml` that exists and no `--reconfigure` changes nothing, as `--answers` does. The workflow that `init` generates to run `check` uses `fetch-depth: 0`, because the rule of `branch` reads the commits of the branch.

Run the approval of each document with `spec-dna approve <slug> <artifact>` in a terminal of your own ([commands.md](commands.md#approve)).

A file that has no `[change]` table has the policy `none`. For it, the answer `none` writes no table, and another policy writes the table. With `--reconfigure`, the current values are the defaults. `init` keeps `high-risk-paths`, `shared-paths`, `max-fanout` and the layers of `high-risk-layers` that the graph has. If the file has a `[change]` table with no `gate`, the profile sets SD910. Question 5 then proposes the gate with the same severity: `warn` for `lite`, `block` for the other profiles.

A policy other than `none` needs the `intent` layer, because a change is the folder `intent/<slug>/`. The graphs `small` and `default` have it. If the layers of `custom` have no `intent` layer, the preview says so, and `init` writes the policy `none`.

With a policy other than `none`, `init` prints the `CODEOWNERS` line `docs/intent/*/spec.md @OWNER` in a note of the preview. The path follows the first mixed root and the folder of the `intent` layer. With `--json`, the field `codeowners` has the line, or `null` for the policy `none`. `init` never writes the `CODEOWNERS` file.

Only a higher-risk change has a spec, so the line protects its approval. A higher-risk plan has the same path as a routine plan, so a path rule cannot select it. The repository process must require the owner for a higher-risk plan, for example with branch protection.

Question 7 writes the top key `language = "<tag>"`. The answer `en` writes nothing, because `en` is the default. A tag that is not a BCP 47 tag, such as `German`, stops `init` with exit code 2, and `init` writes no file. The word lists of the lint are English ([config.md](config.md)). When `language` is not English, the checks that use them are off for the whole project (SD801 to SD805 and SD904).

Version 0.5 wrote `[rules] lint = "off"` for this purpose, but `init` does not write it now. A `lint` rule in the current file stays as it is.

Detection proposes the language from the heading aliases that it found: `Entscheidung` gives `de`, and `Decisión` gives `es`. If it finds no alias, it uses the script that most headings have: `Greek` gives `el`. Several languages share the scripts `Cyrillic` (`ru`), `Arabic` (`ar`), `Devanagari` (`hi`) and `Han` (`zh`). A tag from such a script is a guess, and a note says so. An alias can decide between the languages: `Рішення` gives `uk`.

Latin headings with no alias give `en`. If a script has no tag, or the aliases belong to 2 languages, the proposal is `en` and a note in the preview says why. Enter the tag of your language to change it.

A new project gets one mixed root (`docs`, or the directory of `--root <dir>`) with no `default-type`. The folder of a layer gives the type of a document there. For example, `docs/requirements/loans.md` is a `requirements` document. `spec-dna new <type> <id>` writes a document into the folder of its layer. A document with no type and no layer folder gives SD303.

### Parts of the harness

The second prompt of question 12 sets 3 keys of `[harness]`. An omitted word keeps the default below.

| Part | Writes | Default of a new project |
| --- | --- | --- |
| `skills` | The skills `.claude/skills/spec-dna-<name>/SKILL.md`. The 11 names are `brainstorm`, `specify`, `clarify`, `write-plan`, `execute`, `tdd`, `review`, `verify`, `finish`, `debug` and `post-mortem` ([harness.md](harness.md#the-workflow-pack-and-reviewmd)) | If the answer to question 4 is `none`: `none`. Else, at the level `lean`: the skills that are on by default (`spec-dna skill list`; [ADR 0023](adr/0023-default-skills-from-the-release-table.md)). At the level `full`: all 11. At the level `lean`, `lite` proposes only `brainstorm`, `write-plan` and `finish` of them |
| `review-md` | `REVIEW.md` | `true`, and `false` for `lite` |
| `protect-tests` | The hook `protect-tests` in `.claude/settings.json` | `fix-branches`. `off` if `[evidence] tests` is empty, which is the link style `verified-by`, and `off` for `lite` |

- The defaults follow the final answers, so a later answer to question 4 or 6 changes them.
- The descriptions of the 7 skills of the design (D2) add 1,250 bytes or fewer to each request. The 11 skills add 1,900 bytes or fewer. The skill `review` also brings the agent `acceptor`, whose description is part of each request. The profile `lite` has no such agent. A release that enables fewer skills adds fewer bytes. `REVIEW.md` adds none.
- `init` prints the total bytes that the harness adds, and the bytes that the adapters add. The adapters add the line of 400 bytes or fewer and the description of the adapter skill.
- In `--reconfigure`, a part that the current `[harness]` table sets keeps its value. A part with no key in the table gets the default of the profile of the file. So `init --reconfigure` offers the new parts to a project that has none of them.
- A `REVIEW.md` with no harness marker gives `review-md=false`. A skill file with no marker leaves that skill out of the default. A note names each such file, and `init` does not change it.
- A skill file of 0.6 for a name that ended (`spec-dna-intent`, `spec-dna-spec` or `spec-dna-plan`) is different. `init` removes it if it has a marker and you did not edit it. If you edited it, `init` keeps it and names it with `kept <path>: edited by hand (SD501)`. An answer that asks for such a file stops `init` with exit code 2.
- The answer keys are `harness-skills` (an array of names, `[]` for none), `harness-review-md` (`true` or `false`) and `harness-protect-tests`. They need a harness level other than `none`.
- The key `protect-approvals` is no part of the prompt, and no answers key sets it. `init` writes `protect-approvals = true` for the profile `strict` in a new configuration, and in a file that has no such key. A file that has the key keeps its value. The key adds the hook that denies an approval by an agent ([harness.md](harness.md#spec-dna-hook-protect-approvals)).

### The copies in `.agents/skills/`

The value `agents-skills` of question 10 makes `init` write the skills for an agent that reads `.agents/skills/`. For the agents that read this folder, see [agents.md](agents.md#the-copies-in-agentsskills). That text also gives the limit of the test that is the reason for the default.

- The prompt of `standard` and `strict` is `Agent adapters (agents-md, claude-md, skill, agents-skills, none)`. The answers key `adapters` takes the value. An unknown value gives exit code 2 with the message ``adapter `<w>`: use agents-md, claude-md, skill, agents-skills or none``.
- The value writes `agents-skills = true` in `[harness]`, after the line `review-md`. It writes `.agents/skills/spec-dna/SKILL.md` and a copy `.agents/skills/spec-dna-<skill>/SKILL.md` for each skill of `skills`. Each copy has the bytes of its file in `.claude/skills/`. [harness.md](harness.md#the-copies-in-agentsskills) gives the rules.
- The values `skill` and `agents-skills` are independent. The value `agents-skills` writes the adapter copy also when the answer has no `skill`.
- With the level `none` (question 12), `init` writes `[harness]` with `level = "none"`, `agents-skills = true` and `skills`. The parts prompt of question 12 does not run, so `skills` has the skills that are on by default. `init` writes the copies and no other file of the harness.
- `lite` has no such value. Its prompt is `Agent adapters (agents-md, claude-md, skill, none)`, and the answers key `adapters = ["agents-skills"]` gives exit code 2 with the message ``adapter `agents-skills`: use agents-md, claude-md, skill or none``. `init` writes no key in `lite`. A key that you set by hand in a `lite` file stays, and `init` writes the copies that it asks for.
- An answer without the value writes no key for a file that has no key. For a file with `agents-skills = true`, it writes `agents-skills = false` ([Reconfigure](#reconfigure)).
- With `--json`, `files` lists the copies.
- Each copy is a real file. A symbolic link at one of the 12 paths, or at a folder above it, is an error with the key `true` or `false`. It stops `init` and `init --reconfigure` with exit code 1. The message names the link. `init` writes and removes no file then, because a link can lead to `.claude/skills/`. `upgrade` has the same rule.
- `check` gives one finding for each link, at the path of the link: SD504 with `true`, and SD502 with `false`. With no key, `init` and `check` do not read `.agents/skills/`.
- A file at the path of a copy that is not text has no marker. Thus `init` stops with exit code 2 as for a text file with no marker. `check` reads such a file as it reads the base, so the finding is the same in both and is not new.
- To remove the copies, set `agents-skills = false` and run `init`. With `true` and the level `none`, `init --reconfigure` keeps the key and the copies.

### Evals

The answer `skeleton` of question 14 writes the starter files of the evals. [evals.md](evals.md#start) lists them. `init` starts no run. It adds no root and no text to an agent request, so the output of `context` does not change.

- `init` writes each starter file once and never again. A file that exists stays, and a note names it. You can edit each file.
- The folder is `evals`. If git lists a file under `evals/`, the folder is `.spec-dna/evals`, and a note says so.
- `skeleton` with a current `[evals]` table keeps the table as it is and writes no file. `none` with a current table removes the table and keeps the files, and a note says so.
- No starter file is Markdown. The folder of the evals is never part of a root, so a later fixture can hold Markdown files.
- `init` writes the workflow only for the CI answer `github` of question 11. CI runs no eval until you set the repository variable `SPEC_DNA_EVALS` ([evals.md](evals.md#the-ci-job)).
- After a write that created the workflow, `init` prints "To run the evals in CI, set the secret and the variable:". Then it prints `gh secret set ANTHROPIC_API_KEY` and `gh variable set SPEC_DNA_EVALS --body true`.
- `init --json` has the field `evals_commands` with these 2 commands, or an empty array.
- The check SD918 (each incident needs an eval) needs the table `[evals]`.

### The system model

After question 14, `init` can ask one more prompt: "Does the project want a system model (LikeC4)? (yes, no)". The default is `no`. The prompt has no number, so the limit of 14 numbered questions stays. `init` asks it in a new project and with `--reconfigure`, in `standard` and `strict`, with a change policy other than `none` and no table `[system]`. Without a terminal, the answer is `no`. A tree with no yes gets the same files as in 0.11.0 ([ADR 0063](adr/0063-the-system-model-is-a-likec4-export.md)).

On `yes`, `init` lists the candidates and asks which to keep. Enter keeps all of them, and `none` keeps none. A candidate is one of these items:

- a directory with a package manifest (`package.json`, `Cargo.toml`, `go.mod`, `pyproject.toml`, `pom.xml`, `build.gradle` or a file `*.csproj`) or a `Dockerfile`;
- a service of a compose file (`docker-compose.yml`, `docker-compose.yaml`, `compose.yml` or `compose.yaml`, under the key `services`);
- the `Dockerfile` of the root.

A directory has at most 3 levels below the root. The root has no candidate of its own. A folder `node_modules`, `target`, `vendor` or `.git`, and a folder that starts with a dot, give none. `init` reads the same listing of files as the detection. A service with the name of a directory is one candidate. A directory inside another candidate is a component of it.

After the confirmation, `init` writes these files:

- `docs/system/model.c4` (the folder is `[system] model`): the specification with the kinds `system`, `container` and `component`, one `system` named from the folder of the repository, one `container` for each candidate, and the view `index`. A directory has the metadata `paths '<directory>/**'`. A service has no `paths`. The system element owns `scripts/system-build.sh` when that script is the build line, so SD653 does not report the script. A name has ASCII letters, digits, `-` and `_`, and each name is unique among its siblings. A name that LikeC4 reserves gets a final `_`. The title is the name of the folder. The source passes `likec4 validate` of the pinned version.
- the table `[system]` with `likec4 = "1.62.0"`, the version that this release pins, and the glob `docs/system/**` in `[change] watch-paths`.
- the build line: a target `system` in an existing `Makefile` (the name also goes into the first `.PHONY:` line that has no comment), or else the script `scripts/system-build.sh` with the mode 0755.
- the line `/.spec-dna/system.json*` in `.gitignore`.
- the server `likec4` in `.mcp.json`, with `npx -y @likec4/mcp@1.62.0` and the variable `LIKEC4_WORKSPACE`.

`init` never overwrites a file of this list. If `docs/system/model.c4`, the script, a target `system`, the line of `.gitignore` or a server `likec4` exists, the file stays and a note says `kept <file>` and why. A `.mcp.json` that is not a valid JSON object stays too. The report names each file that `init` writes. `--dry-run` shows the plan and the diffs and writes nothing. A second run changes nothing. With `--reconfigure`, `spec-dna.toml` changes together with other files, so SD503 reports the change: commit the other files first, and `spec-dna.toml` in a change of its own.

The answers file has the key `system` (`true` or `false`) and the key `system-candidates` (a list of the names that the prompt shows, `[]` for none). The key `system = true` is an error in `lite` and with the policy `none`. For a project that has spec-dna, `spec-dna adopt --system` does the same ([commands.md](commands.md#adopt)). The model is then in `docs/system`, and `spec-dna system build` makes its export ([commands.md](commands.md#system-build)).

## Preview and files

The preview starts with the 14 answers and how `init` applied each one. A line gives the number of the question, the value, and what it writes. It also says if the value is the default of the question or a change. An answer that equals the default and writes no key or file says `writes nothing`. For example, answer 3 (`none`) writes no `areas` key.

Answer 2 writes the `[layers.<name>]` tables. Answers 4 and 5 write the `[change]` table. Answer 12 (the harness level) writes the `[harness]` table and the harness files. Answer 13 (the models) writes the `[harness.roles]` table. Answer 14 (the evals) writes the table `[evals]` and the starter files.

If the level is `none`, answer 13 shows `-` and says `writes nothing`. A `note:` line follows the answers for the layers that `init` added to the graph and for a folder of proposals.

Then the preview shows the full `spec-dna.toml` and each file to create or change:

- `spec-dna.toml`
- the generated line in `AGENTS.md` and `CLAUDE.md`, and the skill `.claude/skills/spec-dna/SKILL.md`. The line is the same for each agent. It never imports another file
- with the value `agents-skills`: `.agents/skills/spec-dna/SKILL.md`, and a copy `.agents/skills/spec-dna-<skill>/SKILL.md` for each skill of `skills`
- for `github`: `.github/workflows/spec-dna.yml` (the job of [the CI guide](guides/ci.md#the-job)). If the file exists, `init` does not change it.
- for the answer `skeleton`: the starter files of the [evals](#evals), and for `github` also `.github/workflows/agent-evals.yml`
- a local hook at the end of `.pre-commit-config.yaml` (only if `repos:` is its last top-level key), or one line in `.husky/pre-commit`. The hook runs `spec-dna check --staged`, which checks the git index: a commit records the index, not the working tree. A hook that 0.4.1 wrote (`spec-dna check`) reads the working tree. `init` changes that exact line in place when it runs again (also when `spec-dna.toml` exists), and the preview shows the diff. It does not change any other text of a hook.
- the harness files of the Claude Code adapter, if the level is not `none`. They are `.claude/agents/*.md`, `.claude/agents/model-team.md`, the skills `.claude/skills/spec-dna-<name>/SKILL.md`, `REVIEW.md`, the model-team line in `CLAUDE.md` and `.claude/settings.json`

`init` writes and removes no file through a symbolic link ([Writes and symbolic links](commands.md#writes-and-symbolic-links)). Before it reads the configuration, asks a question or reads an answer file, `init` checks each file that it can write, for each profile and each answer: `spec-dna.toml`, `AGENTS.md`, `CLAUDE.md`, the agent files `.claude/agents/*.md` (also `model-team.md`), the skill files `.claude/skills/*/SKILL.md`, `.claude/settings.json`, `REVIEW.md`, `.github/workflows/spec-dna.yml`, `.github/workflows/agent-evals.yml`, `.pre-commit-config.yaml`, `.husky/pre-commit` and the starter files of the evals (`evals/` or `.spec-dna/evals/`). It checks each folder in the path of these files too, such as `.claude`, `.claude/agents`, `.github`, `.github/workflows` and `evals`. A link at one of them stops `init` with exit code 1, also a link that points outside the repository or to nothing, whatever the answers are, and `init` asks and writes nothing. The copies in `.agents/skills/` have their own rule (see below). It checks the other paths of the plan before the preview, also with `--dry-run`. A `CLAUDE.md` that is a link to `AGENTS.md` stops `init` with exit code 1. Replace the link with a file that holds the line `@AGENTS.md`, then run `init` again. Claude Code reads `AGENTS.md` through this import, so `init` writes its line in `AGENTS.md` only.

If one of these files exists and is not valid UTF-8, `init` stops with exit code 1 before its first question and before its first write, also with `--dry-run` and `--answers`. This includes the files of the project in `.claude/agents/` and `.claude/skills/`, which `init` reads to find a name that 2 files use. A file that exists and cannot be read (for example, a file with no read permission) stops `init` in the same way, and `init` never treats it as absent. The message names each such file by its path, and `init` changes nothing. Convert the file to UTF-8 or make it readable, commit it, then run `init` again. So `init` never replaces such a file with its generated text. A `spec-dna.toml` that is not UTF-8 gets the same message.

The harness block of the preview shows each harness file with `create`, `change` or `remove` and a note. It also shows the warnings and the reasons for disabled roles. When `init` creates or changes `.claude/agents/Explore.md`, a note says that the file replaces the built-in `Explore` subagent of Claude Code. The note also says how to remove it: `researcher = { claude-code = "none" }` and `init --reconfigure`.

The block shows the bytes that the harness adds to each request of the main session. After a write, `init` tells you to restart Claude Code.

The block also has a note on the hooks. The first condition that is true selects the version that the note names:

- 0.8.2: a command of these hooks has a flag `--state`, `--agent` or `--blocked`. This is the default of a new project of `standard` or `strict` (`card-agents = ["spec-dna"]`).
- 0.8.1: `subagent-card` or `fix-limit` writes its hook entries.
- 0.7.0: `protect-approvals` writes its hook entry.
- 0.6.0: `protect-tests` writes its hook entry.

If no condition is true, the note is `Each teammate needs spec-dna 0.5.0 or later on PATH for the hooks.`

After the list, the preview gives the diff of each file other than `spec-dna.toml`. This includes the harness files and the files that `init` removes. A new file shows as a diff against `/dev/null`. A file that `init` removes shows as a diff to `/dev/null`.

`--dry-run` shows the same diffs, even for a project that has a `spec-dna.toml` already (`init` then updates the adapters only). With `--json`, each entry of `files` has a `diff`.

A new project and `--reconfigure` also give `notes`, `warnings`, `codeowners` and `answers` with the 14 answers. The field `number` of an answer is the number of the question. The field `default_type` of a detected root is `null` for a mixed root with no `default-type`. With a `spec-dna.toml` that exists, `--dry-run --json` gives `files` with the same entries, and `harness`.

The skill lists the types of the project: the types that a layer has. If `spec-dna.toml` has the key `types`, the skill lists only the types of that key. `spec-dna layer add` writes the new skill with `spec-dna.toml`, except a skill with a hand edit. If you change the layers in another way, or the skill has a hand edit, run `spec-dna init` to update the skill. Otherwise `check` reports SD502.

For GitLab CI and lefthook, the preview gives the text to add manually. `init` checks that it can read the new `spec-dna.toml` before it writes a file.

`--json` has a `harness` object. Its fields, in this order, are `level`, `files` (each has `path`, `action` and `note`), `kept` (the `kept` lines), `warnings`, `notes` and `request_bytes`. `notes` is a list of text. It holds the notes of the harness block, for example the note that `.claude/agents/Explore.md` replaces the built-in `Explore` subagent. The list is empty if `init` has no note to give.

The adapter skill `.claude/skills/spec-dna/SKILL.md` also has the block of the 5 disciplines. It also has the rule that a spec-dna skill replaces a general skill of the same stage ([harness.md](harness.md#disciplines)). With the table `[system]`, it ends with 1 paragraph that names the model folder ([agents.md](agents.md#instruction-files)). `init` with no `--reconfigure` writes it and never edits `spec-dna.toml`.

`init` writes the harness files as [harness.md](harness.md) says. It changes `.claude/settings.json` by a merge, and it keeps each key that it does not set. It does not replace a file that it did not generate.

If `.claude/settings.json` of the project has `enabledPlugins` with a plugin whose name has the word `superpowers`, `init` prints a note for the harness. The note says these things:

- A spec-dna skill replaces a general skill of the same stage.
- Nothing proves the choice of Claude Code.
- `init` does not move a file that the plugin writes, such as `docs/superpowers/specs/`: exclude that folder from the roots.

`init` reads this file of the project only, never a file of the home folder. `init` changes no other part of the plugin setup. The note is in the `notes` of the `harness` object of `--json` too.

`init` refuses the harness and exits with code 2 in these cases:

- git ignores `.claude/agents` or `.claude/settings.json`. A team cannot commit the files.
- An answer sets a role to a model, and a file that `init` did not generate has the agent name of that role. Set the role to `none`, or rename the agent.
- `.claude/settings.json` is not valid JSON.

## The candidates of `adopt`

`init` edits no document. In a tree of 30 documents or more, it names the documents that can go into the layers that `context` serves to each target. These are the candidates of [`adopt`](commands.md#adopt), with the configuration that `init` plans.

Each line gives the path, the type, the size and the signals. The preview shows the list, and a run with no preview prints it after the write. With `--json`, the object has the field `candidates`, each with `path`, `type`, `characters` and `signals`. In a tree below 30 documents, `init` prints no list, and the object has no such field.

A run that only updates the adapters of an existing `spec-dna.toml` prints no list.

After the write, commit the files of `init`. Then run `spec-dna adopt --dry-run`.

## Spell checkers

A spell checker can rewrite the hashes that spec-dna writes in text. The hash is a word to the checker. A marker with a changed hash gives SD501. A record with a changed hash fails `check`. The hashes have these forms:

- `h:<16 hex digits>` in each marker: `<!-- spec-dna v… h:… -->`, `<!-- spec-dna:begin … h:… -->` and `<!-- spec-dna harness … h:… -->`;
- `@<16 hex digits>` in a `CHANGE` or `REMOVE` delta line;
- `tree = "<16 hex digits>"` and `brief = "<16 hex digits>"` in an acceptance record (`acceptance.toml`);
- 64 hex digits in `[spec-dna-sha256]`.

A test of `typos` 1.52.0 found the hashes of the markers and the hashes of the 2 lines of a record: `tree` and `brief`. Its pre-commit hook writes its fixes by default. The pattern below also covers the delta form. `codespell` and `cspell` found nothing in these forms.

Add this line under `[default]` in `_typos.toml`, `typos.toml` or `.typos.toml`. If the file has a line `extend-ignore-re` already, replace it with this one: a second line with that key stops `typos`. If that line holds other patterns, add this pattern to its list.

```toml
[default]
extend-ignore-re = ['(?:h:|@|tree = "|brief = ")[0-9a-f]{16}\b']
```

With another tool, exclude the regular expression `(?:h:|@|tree = "|brief = ")[0-9a-f]{16}\b`. The pattern `\b[0-9a-f]{16}\b` covers the same forms, and any other 16-digit word.

`init` and `upgrade` print the line `note:` for a project that runs the hook `typos` and has no such setting. The detection reads the text of the files with no YAML parser.

A line of `.pre-commit-config.yaml` is the hook when it is `id: <name>` or `entry: <command>`. The detection first removes its indent, a leading dash and a trailing comment. The name, or the first word of the command, must be `typos` or start with `typos-`.

`init` and `upgrade` print no note if `.pre-commit-config.yaml`, `_typos.toml`, `typos.toml`, `.typos.toml` or `pyproject.toml` has a line that guards the hashes. Such a line has the text `[0-9a-f]{16}`. It guards the markers, the delta lines and the lines of a record. A line does it in one of 2 ways:

- It names the text `tree =` and the text `brief =`, as the pattern above does.
- It names neither `h:` nor `@`, so the pattern is any 16-digit word.

The pattern of 0.8.1, `(?:h:|@)[0-9a-f]{16}\b`, covers the markers and the delta lines only. A project that has it gets the note again. `init` prints the note in each mode (a preview, a write and `--reconfigure`), and `upgrade` prints it after the `next:` line.

## A hook that runs the tests

A pre-commit hook that runs the tests can write a test report again at each commit. The stamp of the report is then stale, and `check --reports` gives SD614. A hook can run the tests and have neither `spec-dna evidence stamp` nor `spec-dna evidence run`. For each such hook, `init` and `upgrade` print one line `note:`. The note names the id of the hook. It also names `spec-dna evidence run -- <test command>` as an entry that runs the tests and stamps the reports of the run.

[Test reports](test-report.md#a-hook-that-runs-the-tests) gives the setup that keeps the stamp fresh.

The detection reads the text of `.pre-commit-config.yaml` with no YAML parser. A line `- id: <name>` starts a hook. A hook runs the tests when its `entry:` does. The `id:` is a name, not a command: the hook `name-tests-test` of pre-commit-hooks checks file names and gets no note.

**Commands.** The scan reads each shell command of the entry apart (they end at `&&`, `||`, `;`, `|` and a new line). A command runs the tests when it has one of these commands, as words in a row:

- `pytest`, `unittest`, `nextest`, `jest`, `vitest`, `gotestsum`, `rspec`, `phpunit`, `tox` or `nox`
- `cargo test`, `npm test`, `npm run test`, `yarn test`, `pnpm test`, `bun test`, `go test`, `dotnet test` or `make test`

The build tools `mvn`, `mvnw`, `gradle` and `gradlew` count only with a goal that runs the tests after them:

- for Maven: `test`, `verify`, `install`, `package`, `surefire`, `failsafe` or `integration-test`
- for Gradle: `test`, `check`, `build`, `connectedCheck`, `connectedAndroidTest` or `integrationTest`

Thus `mvn spotless:apply` and `./gradlew ktlintFormat` get no note. A flag that skips the tests cancels the command: `-DskipTests`, `-DskipITs`, `-Dmaven.test.skip`, `-x test`, `--exclude-task test`, `--collect-only`, `--help` and `--version`. A command with `eslint`, `prettier`, `stylelint`, `tsc` or `codespell` never counts, also with the name of a test tool in an argument. A word is a run of letters and digits, in any case.

**Forms of an entry.** The scan reads the entry in these forms:

- on one line
- in a block (`entry: |` or `entry: >`)
- in a flow group that starts a hook (`- {id: x, entry: pytest}`) or a list (`hooks: [{...}]`)

A `#` in a quote is no comment, and `entry:` can be the first key of a hook. A hook whose entry has `evidence stamp` or `evidence run` gets no note. A hook with no `entry:` gets no note, because its command is in another repository.

The scan misses a runner that is not in the list. It can name a hook that writes no report, so the note says "if it writes a report". `init` prints the note in each mode (a preview, a write and `--reconfigure`). `upgrade` prints it with the other notes. `init` and `upgrade` do not change the hook.

## Answers file

An answers file is TOML. Each key is optional. An absent key keeps its default.

```toml
profile = "standard"
graph = "default"               # "small", "default" or "custom"
areas = ["valves", "sensors"]   # folders of requirements/; [] or "none": one folder
change-policy = "three-class"   # "three-class", "two-class" or "none"
change-large-change = { files = 100, lines = 10000 }  # replaces the default of large-change
change-watch-paths = ["CONTRIBUTING.md"]  # globs; [] for none; replaces the detected list
gate = "block"                  # "block", "warn" or "off"; not used with the policy "none"
# persons only; [] for none; an agent address gives exit code 2
approvers = ["you@example.test"]
evidence = "warning"            # "profile", "off", "warning" or "error"
evidence-style = "both"         # "covers", "verified-by" or "both"
language = "en"
outcome-headings = ["Entscheidung"]
amendment-headings = ["Nachtrag"]
mapping = "accept"
drop = ["docs/archive"]         # detected roots to drop
budgets = "default"             # "default", "relaxed", "tight" or "off"
# also "agents-skills" in standard and strict, or "none"
adapters = ["agents-md", "claude-md", "skill"]
ci = "github"                   # "github", "gitlab" or "none"
hook = "pre-commit"             # "pre-commit", "husky", "lefthook" or "none"
base = "main"
harness = "lean"                # "none", "lean" or "full"
harness-models = ["orchestrator=opus:xhigh", "verifier=sonnet:medium"]
harness-deny = ["NotebookEdit"] # tools that no agent gets; replaces the default
# [] for none; the default follows the policy and the level
harness-skills = ["brainstorm", "specify", "clarify", "write-plan", "review", "finish", "post-mortem"]
harness-review-md = true
harness-protect-tests = "fix-branches"  # "fix-branches", "always" or "off"
evals = "skeleton"              # "none" or "skeleton"
system = true                   # the system model (LikeC4); not in lite or with the policy "none"
system-candidates = ["api"]     # the candidates to keep; [] for none; the default is all
write = true                    # false: the preview only

[[roots]]                       # optional: these roots replace the mapping
path = "docs"
type = "mixed"
default-type = "requirements"
```

The `[[roots]]` tables use the keys of `spec-dna.toml` ([config.md](config.md)).

The answers keys `change-large-change` and `change-watch-paths` replace the detected values of the keys of [the class floor](#the-keys-of-the-class-floor). `change-large-change` is an inline table `{ files, lines }`, with the rules of the key `large-change` ([config.md](config.md#the-class-floor)). `change-watch-paths` is a list of globs. A bad value gives exit code 2 and a message that names the answers key. In `lite`, `init` writes neither key, also with an answers key. It prints the line ``note: the answers keys `change-large-change` and `change-watch-paths` have no effect in `lite`; SD917 is off`` for each run whose answers file has one of them.

The answers key `types` of 0.5 does not exist in 0.6. An answers file with this key gives an error that names `graph`. The key `types` of `spec-dna.toml` stays: it narrows the types of the layers. `graph = "custom"` is only for `--reconfigure`, because a new project has no layers to keep.

`harness-models` has one `role=model[:effort]` word for each role that you change. A role that is not in the list keeps its default. A role that the level does not include is an error. The model `none` disables a role, and `inherit` writes no model.

The text after the last `:` is an effort if it has no digit, also when it is empty. An unknown effort is an error: `opus:x-high` and `opus:` give `unknown effort`. Text with a digit is part of the model name.

A suffix with a digit, such as `:0` in a cloud model id, stays part of the model.

## Reconfigure

`init --reconfigure` asks the questions again. The defaults are the current values. They are the profile, the graph (`custom`), the areas, the evidence rule, the test globs, the roots and the evals state (question 14).

With `custom`, `init` writes the current `[layers.<name>]` tables again, in the same order. A file that has no such tables stays without them. Another answer replaces the tables. If the new graph has no layer for the type of a root, `init` adds the layer, as the mapping rules above say. A second run of `init --reconfigure` reads the added layer as a current table, so it adds none twice.

`init` does not change the keys that no question asks for, with one exception: it adds the type of each layer that it adds to the list `types`, as `layer add` does. The keys are:

- `install-source`, `self-urls`, `types` (except the added types), `[repos]`, `[lint]`, `[context]`, `[groups]`, `[templates]` and `[owners]`
- the table `[evals]`, as question 14 says: `skeleton` keeps it as it is
- the keys of `[change]` that no question asks for: `high-risk-layers`, `high-risk-paths`, `large-change`, `watch-paths`, `shared-paths`, `max-fanout`, `max-task-files`, `free-task-fields`, `acceptance-for`, `higher-risk-acceptors`, `max-record-bytes`, `invariants`, `approval` and `base`
  - `max-task-files`, `free-task-fields`, `acceptance-for`, `large-change` and `watch-paths` stay only if the file sets them. An answers key can set `large-change` and `watch-paths`.
  - `higher-risk-acceptors` and `invariants` stay as the file sets them, and `strict` writes them for a file that has no such key. A value that equals the default of the profile stays.
  - `base` is the local branch of the change checks. `init` never asks for it, and it stays as you set it.
  - `high-risk-layers` stays only if it is not the default of the current graph. If it is that default, `init` writes the default of the new graph. Thus a file that changes from the small graph to the default graph gets `["interfaces", "rules"]`. In each case, `init` writes only the layers that the new graph has. A list that you set, such as `[]`, stays.
  - The answers of questions 4 and 5 replace `policy` and `gate`.
- `language`: it is the default of question 7. The answer `en` removes the key
- every rule of `[rules]`. An answer replaces only the rule of its group: `evidence` and `budgets`.
- the test globs
- the `[budgets.<type>]` tables, unless the budget level changes
- the table `[budgets.area]`, also when the budget level changes
- `[conventions]`
- the section keys of each root (`required-sections`, `amendment-sections`, `history-sections`, `companion-sections`, `live-sections`), and its budget, profile and rules keys. A root with no `default-type` keeps none. A section key that equals its default (`live-sections = { decision = ["Status"] }`) is not written

The harness has the current `[harness]` table as its defaults. `--reconfigure` also offers the parts that a project has not yet, such as the skills, `REVIEW.md` and `protect-tests`.

Question 10 offers the default of `lite`, also in `standard` and `strict`. It adds the value `agents-skills` only when the file has `agents-skills = true`. So a reconfigure with no terminal adds no key, and it never turns `false` into `true`.

In `standard` and `strict`, an answer with the value writes `true`. An answer without the value, for a file with `true`, writes `false` and keeps the key. `init` then removes each copy that has no hand edit, and it keeps an edited copy with a `kept` line. `lite` hides the value, so `--reconfigure` keeps a key that you set by hand there.

A smaller level removes the generated files that it no longer produces, if you did not edit them. These files include the skills and `REVIEW.md`. It removes the model-team line and the hook handlers too.

`init` keeps each key of `.claude/settings.json` that the new configuration no longer sets, and it prints one `kept` line for each key. Remove these keys manually. The one exception is `advisorModel`: `init` removes it when its value is the one that 0.10.4 wrote for the old configuration. Another value stays, with one `kept` line. At the level `none`, the key stays with any value: `init --reconfigure` from a `[harness]` table at the level `none` prints the `kept` line, but plain `init` at the level `none`, and `init --reconfigure` on a file with no `[harness]` table, print nothing ([harness.md](harness.md#generated-files)).

`init` does not edit the key `types`. If the answer to question 4 is not `none`, and the `types` list lacks `intent`, `spec` or `plan`, `init` prints `warning: the policy <p> needs the types intent, spec and plan; add <list> to types in spec-dna.toml`. A file with no `types` key allows each type, so it gets no warning. With `--json`, the warning is in the top-level field `warnings`.

`init` does not keep the comments of the old file. The preview shows the new file before `init` writes it.

## Upgrade

`init` with a `spec-dna.toml` that exists and no `--reconfigure` updates the generated files of the pinned version. `spec-dna upgrade` moves the pin, and it writes the same files. These rules apply to `init`:

- `init` updates the adapters and the skill. With `agents-skills = true`, it also writes the copy `.agents/skills/spec-dna/SKILL.md`. The skill lists the types of the layers of the project. `init` also changes the exact hook line that 0.4.1 wrote, `spec-dna check`, to `spec-dna check --staged`. The harness upgrade below comes after these changes.
- A configuration with no `[harness]` table (spec-dna 0.4 or older) gets no harness. Run `init --reconfigure` to add it.
- `init` regenerates the harness files of a configuration with a `[harness]` table. These files are the agent files and the skills of `[harness] skills`. They are also the copies of these skills in `.agents/skills/` if `agents-skills` is `true`, and `REVIEW.md` if `review-md` is `true`. `init` writes each generated file that you did not edit, and each file that is absent. It changes the model-team line and the settings entries that differ. It prints each path that it writes.
- `init` keeps a generated file that you edited, or that has text after its marker, and it prints `kept <path>: edited by hand (SD501)`. `check` reports the file. Delete it. Then run `init` to generate it again.
- `init` removes no file on this path, with 3 exceptions. It removes an unedited skill file of 0.6 for a name that ended ([harness.md](harness.md#upgrade-from-06)). With `agents-skills = false`, it removes each unedited copy in `.agents/skills/` and keeps an edited copy with a `kept` line. `upgrade` does the same. It also removes an unedited `.claude/agents/fallback-advisor.md` of 0.10.4, and `upgrade` does the same ([harness.md](harness.md#the-advisor-role-ended)). With no key, `init` and `upgrade` do not read `.agents/skills/`. Otherwise only `--reconfigure` removes files.
- `init` with a configuration and `upgrade` read no answer of question 10. They write `claude-md` and `skill`, and `agents-md` when `AGENTS.md` exists or `CLAUDE.md` does not. Only the key `agents-skills` lasts. So a project that answered `agents-md` and `agents-skills` only gets the Claude Code adapter files at its next `init` or `upgrade`.
- `init --dry-run` on this path shows the diff of each file, also of the harness files. With `--json`, `files` has a `diff` for each file.
- `spec-dna upgrade` also reads the agent files of the project in the tree of `HEAD` ([above](#a-project-with-agent-files-of-its-own)). If there are some, it adds `return-states = []` to a `[harness]` that has no such key. It also adds `card-agents = ["spec-dna"]` to a file that sets `subagent-card = true` and has no such key. It prints a `note:` line for each line that it adds, and it changes no key that the file sets. `init` on this path adds none.
  - When it adds both lines, it writes `card-agents` before `return-states`, as `init` does. Thus a later `init --reconfigure` changes no line of `spec-dna.toml`.
  - The note of `return-states = []` depends on the project. If no state runs, the note says that nothing changes now: ``note: <n> agent files of the project: upgrade wrote [harness] return-states = []; no hook or skill of this project uses the states, so nothing changes now``. The line changes no generated file. No state runs when each of these is true:
    - `subagent-card` is not `true`.
    - `fix-limit` is absent or `0`.
    - `skills` has no `execute`, or the profile is `lite`.

    In another project, the note says that `upgrade` disabled the return states, as in 0.8.2.
- `upgrade` adds no key `agents-skills`. With the key `true`, it writes each copy at the text of the new version, and it keeps an edited copy and names it.
- A project of `standard` or `strict` can have a `[harness]` table and no such key. For such a project, `upgrade` prints this line when its plan is not empty: `note: set [harness] agents-skills = true to write the skills also into .agents/skills/, which Codex and Gemini CLI read`. A project of `lite`, a project that has the key and a file with no `[harness]` table get no note. To add the copies, set the key and run `init`. Commit `spec-dna.toml` and the copies in a change of their own, because SD503 counts other files.

Next: [Test reports](test-report.md).
