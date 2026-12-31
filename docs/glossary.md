# Glossary

This page lets you look up a term of spec-dna. Each term has one meaning. The pages of this documentation use these terms and plain words only. The column "Name in 0.5" gives the old name of a term that version 0.6.0 renamed.

| Term | Meaning | Name in 0.5 | Page |
| --- | --- | --- | --- |
| acceptance record | The file `acceptance.toml` in the folder of a change, then `.spec-dna/accepted/<slug>.toml`. An acceptor writes it: what it tried, what it found and its result. It binds to the code paths of the change by a hash. A change needs one when `[change] acceptance-for` asks for it | | [commands](commands.md#accept) |
| acceptor | An agent that did not write the code of a change. It runs the prompt line that `next` gives, reads the brief as the output, reviews the change, tries to break it, and writes and commits the acceptance record. It edits no code | | [commands](commands.md#accept) |
| acknowledgement | The act of an approver on the deviations of an acceptance record. With `approval = "branch"`, `spec-dna approve <slug> acceptance` adds the e-mail of the approver to `acknowledged-by`, and SD932 and SD934 check it. With `approval = "base"`, the merge of the pull request does it | | [diagnostics](diagnostics.md#the-acknowledgement-with-branch) |
| adapter | A part of spec-dna for one agent or one file format: the line in `AGENTS.md` (`agents-md`) or `CLAUDE.md` (`claude-md`), the skill (`skill`), the copies of the skills in `.agents/skills/` (`agents-skills`), or the `claude-code` adapter of the harness, the evals and the transcripts | | [agents](agents.md) |
| advisor | A role of spec-dna 0.10.4 for a second, stronger model. It ended in 0.11.0, because Claude Code turns the advisor feature off on 2027-01-05. `spec-dna upgrade` removes the files that it wrote for it | | [harness](harness.md#the-advisor-role-ended) |
| alias | An earlier id of a document or a requirement. A reference to an alias resolves to the current id | | [concepts](concepts.md#ids-and-requirements) |
| always served | A document that `context` gives to each target: a rule with no `applies-to` or with the entry `**`, or a top file with the entry `**`. A document of an `on-request` layer is not one | | [commands](commands.md#stats---order) |
| amendment section | A section of an accepted decision that can grow after the acceptance. The default name is `Amendments` | | [config](config.md) |
| approval commit | A commit of an approver in the branch that changes the `status` line of one artifact file to `accepted` or `approved`. With `[change] approval = "branch"`, it counts as an approval for the work after it | | [change guide](guides/approve.md#the-approval-commit) |
| approve | Set the status `accepted` or `approved` in a commit, and merge the commit with a pull request. The command `spec-dna approve <slug> <artifact>` does it for one artifact, and it is for a person | | [commands](commands.md#approve) |
| approver | A person whose author e-mail is in `[change] approvers`. Only the approval commits of an approver count. The address of an agent or a bot is no approver (SD926) | | [config](config.md) |
| arm | One of the 2 setups that `eval run --ab` compares on the same evals: `with` the skill and `without` it | | [evals](evals.md#run-the-arms) |
| area | A topic folder under `requirements/`. For the roll-up, a folder of any depth under the folder of the layer `requirements` is an area, and the path `summaries/<area>.md` is its summary | | [config](config.md), [types](types.md#summary) |
| base | The commit that `check` compares with the head. Without `--base`, it is `HEAD`. With `--base <rev>`, it is the merge base of `<rev>` and `HEAD`. The change checks use the merge base of `--base`, of `origin/HEAD` or of the branch of `[change] base`, with `HEAD` | | [concepts](concepts.md#the-gate) |
| base follow-up | A follow-up (`kind = "base"`) of an acceptance record that a base edit made stale. An agent that did not write the work reads only the diff of the base, and it runs the commands of the plan that tie to the changed paths. It keeps the acknowledgement of an approver. A chain has at most 3 | | [commands](commands.md#accept) |
| base tree, head tree | The files at the base commit and at the head of a change. A gate reads an approval from the base tree. With `[change] approval = "branch"`, it also reads the approval commits of the branch | | [concepts](concepts.md#the-change-lifecycle) |
| batch | The records of one result file of `eval run --ab`, in one file `bench/results/evals/<stamp>-<target>.jsonl`. For each name, the newest batch that has records of the name gives the row of the table of the release | | [evals](evals.md#the-records-of-a-release) |
| binary of the pin | The installed binary of the version that `spec-dna.toml` pins. It is the file `<versions>/<pin>/bin/spec-dna`. When the pin is 0.8.0 or later and older than the running binary, each command but `upgrade`, `hook`, `outline`, `skill show`, `eval records` and `eval verdict --release` runs it, with the same arguments | | [quickstart](guides/upgrade.md#keep-2-versions) |
| blocker | A finding of an acceptance record that breaks a requirement, a delta line, an invariant, a rule of the project or a command of `Proof`, loses data, or opens a security hole. It gives the result `rejected`. The other findings are notes | | [commands](commands.md#accept) |
| brief | The text that `spec-dna accept <slug> --brief` prints. It has the task of the acceptor, the change files, the scope, the paths and the tree. The last line has the hash of this text. The acceptor runs the command and reads the text as its output | | [commands](commands.md#accept) |
| budget | The soft and the hard limit of the body characters of one document | | [config](config.md#budgets) |
| budget debt | The documents over the hard budget of their type in the base. There is no debt file | | [config](config.md#the-comparison-with-the-base) |
| candidate | A document that `adopt` lists because `AGENTS.md` or `CLAUDE.md` names it, or its file name or title has a word of the word list | | [commands](commands.md#candidates) |
| carry | The rule that keeps the counted entries of `acknowledged-by` over a commit that only adds or fills a base follow-up. The key `carried` of the entry lists the entries. The walk of the commits computes the list again. With `approval = "base"`, the list is empty | | [diagnostics](diagnostics.md#the-acknowledgement-with-branch) |
| chain of replacements | Decisions that supersede one another in sequence, up to an `accepted` one | | [diagnostics](diagnostics.md#a-chain-of-replacements) |
| change | The work that one intent folder describes, from the intent to `finish` | | [change guide](guides/change.md) |
| change class | The weight of a change: `small-fix`, `routine` or `higher-risk` | | [change guide](guides/change.md#choose-the-class) |
| change of the branch | The change that a branch works on. The rows `watch` and `size` of the class floor read only this change. It is a change whose folder the diff touches or that a commit of the branch added, else a started change that the subject of a commit names, else the only started change with an open task whose `Files` match the diff | | [commands](commands.md#the-change-of-the-branch) |
| change policy | The change classes that a project uses: `three-class`, `two-class` or `none` (`[change] policy`) | | [config](config.md) |
| class floor | The table of rows that gives the proposal of the class of a change. The rows are `layer-delta`, `layer-diff`, `path`, `watch`, `size` and `owner`. The proposal is the highest floor of the rows that apply. SD917 reads the rows, and `classify` prints them | | [commands](commands.md#classify) |
| class for the acceptance | The class of a change that decides whether it needs an acceptance record. It is `higher-risk` when the intent of the working tree, of the base tree or of a commit of the branch says so, when `class` is not set, when a shallow clone cuts the branch, or when a row `layer-delta`, `layer-diff` or `path` of the class floor says so. The rows `watch` and `size` do not count. Else it is `routine`. A branch cannot lower it | | [config](config.md#the-acceptance-record) |
| code citation | A file path or a symbol in a code span of a document. `check` reports a citation that does not resolve | | [diagnostics](diagnostics.md#code-citations) |
| concern | An item of the task list in the `Concerns` section of a spec. An approved spec has no open concern (SD919) | | [change guide](guides/change.md) |
| cost per correct outcome | The cost of the runs of one arm, divided by its passes. The verdict of a skill uses the ratio of this value with the skill and without it | | [evals](evals.md#the-verdict) |
| `covers:` tag | A comment in a test, such as `# covers: valves#shutoff`, that links the test to a requirement | | [concepts](concepts.md#ids-and-requirements) |
| current life | The life of the record that the head holds. SD932 reads only the commits of this life, so a mixed commit of an earlier life gives no finding. A commit that deletes the record and moves it nowhere ends the life. The commit of `finish` and its revert continue it for SD932 | | [diagnostics](diagnostics.md) |
| current truth | The requirements, rules and interfaces of the project, in `requirements/`, `rules/` and `interfaces/`. A delta changes them, and SD921 guards them | | [concepts](concepts.md#layers-and-the-graph) |
| decision | A MADR record of a choice. After the acceptance, its text is locked, except its amendment, history and live sections | | [types](types.md) |
| delta | The list of `ADD`, `CHANGE` and `REMOVE` lines in a spec. Each line names a requirement id | | [change guide](guides/change.md) |
| deviation | A difference between the work and the plan or the spec. The builder lists it as an item of `Deviations` in `plan.md`. The acceptor copies it into the acceptance record with a verdict. `finish` prints it | | [types](types.md#deviations) |
| diff risk | The class R0, R1 or R2 of a change of requirement text | change-risk class | [ADR 0001](adr/0001-information-model.md) |
| discipline | A rule that applies to each task, in one line. spec-dna has 5: test first, cause first, proof before done, review is data and isolated work. Each rule names the skill that holds its detail | | [harness](harness.md#disciplines) |
| document id | The path of a document in its root, without `.md` | | [concepts](concepts.md#ids-and-requirements) |
| document in force | A document that its layer keeps forever, with one of these statuses: an `accepted` decision, or an `active` or `deprecated` rule, requirements, interface or procedure document. It and its requirements end only in the way of the type | | [types](types.md#a-document-in-force) |
| eval | A task with checks that tests the agent setup of a project | | [evals](evals.md) |
| event skill | A skill that an event starts: a failure (`debug`) or an incident (`post-mortem`). `next` does not name it | | [harness](harness.md#the-workflow-pack-and-reviewmd) |
| evidence | A test with a `covers:` tag, or a `verified-by` path, that proves a requirement | | [config](config.md#evidence) |
| `finish` | The command that applies the delta of a change, checks the evidence and deletes the intent folder | | [change guide](guides/change.md) |
| fix limit | The number of failed fixes of one shell command at which the hook `fix-limit` tells an agent to stop. A failed fix is a failure of the command after an edit of the same agent. The key is `[harness] fix-limit` | | [harness](harness.md#spec-dna-hook-fix-limit) |
| foundation | The layer of the top files `product.md`, `system.md` and `terms.md` | | [concepts](concepts.md#layers-and-the-graph) |
| front matter | The YAML block at the start of a document, with fields such as `type` and `status` | | [types](types.md) |
| frontier | The set of items that a roll-up document must pin: each active requirement in its scope, and the summary of the highest sub-area that has one in place of the requirements of that sub-area. A `system` document has the whole layer `requirements` as its scope. A `product` document has the `system` documents that have `rests-on` | | [types](types.md#summary) |
| gate | A rule that blocks the next stage of a change until the document of the stage before has approval. spec-dna also calls `check` a gate | | [concepts](concepts.md#the-gate) |
| group | A named set of areas in the configuration. It is a view and never a folder | | [config](config.md) |
| guard | The rule of `refresh` that refuses a document that has a stale pin and whose text is the text of the base. `--holds` writes the pins anyway, and SD645 shows that claim | | [commands](commands.md#refresh) |
| harness | The agent setup that an adapter writes: roles, skills, hooks and `REVIEW.md`. Today only the Claude Code adapter writes a harness | | [harness](harness.md) |
| hash | The first 16 hexadecimal digits of SHA-256 over the normalized text of a requirement or a section | | [concepts](concepts.md#ids-and-requirements) |
| `higher-risk` | A change class with an intent, a spec and a plan. The owner approves the plan | | [change guide](guides/change.md#choose-the-class) |
| hook | A command that the agent runs on an event, for example before a tool call | | [harness](harness.md#hooks) |
| `implements` | A field of an intent. It names an accepted decision, or a section of one, that holds the contract of the change. A field that counts lifts SD917 for the rows `watch` and `size` only | | [types](types.md#fields-of-an-intent) |
| import | The command `spec-dna import speckit\|openspec`. It moves a project of Spec Kit or OpenSpec into the layout of spec-dna with `git mv`, proves that each requirement sentence and each id stayed, and never deletes a source file | | [commands](commands.md#import) |
| incident | A post-mortem record of one event, in `incidents/` | | [types](types.md) |
| indicator | A measure of one stage of the playbook that `stats --sdlc` prints. It is leading or lagging | | [concepts](concepts.md#the-change-lifecycle) |
| instruction file | The file that an agent reads at the start of each session, such as `AGENTS.md` or `CLAUDE.md` | | [agents](agents.md) |
| intent | `intent.md`: the request of one change, in the words of its originator | type `change` | [change guide](guides/change.md) |
| intent folder | `docs/intent/<slug>/`: the folder of one change, with `intent.md`, `spec.md` and `plan.md`. `finish` deletes it | | [change guide](guides/change.md) |
| interface | An API, an event or a tool schema, in `interfaces/` | type `contract` | [types](types.md) |
| invariant | A rule of a `rule` document that a change must keep true. A spec lists it as `<doc-id>#<key>@<hash>` in `Invariants` with `[change] invariants`. The acceptance record answers it | | [types](types.md#invariants) |
| layer | A named set of document types with a place in the graph of stability | | [concepts](concepts.md#layers-and-the-graph) |
| lesson | One fact that a rule, an instruction file or a skill of the project does not state yet, with its target file, its text and its evidence. It enters the repository only after the person accepts it | | [harness](harness.md#lessons) |
| level | The longest `moves-to` path from a layer to a layer with no outgoing edge. Level 0 is the most stable | | [concepts](concepts.md#layers-and-the-graph) |
| life of a record | An unbroken run of commits of the branch that hold `acceptance.toml` in the folder of a change. A commit with no such file ends the life. A life counts as one rejected record when the record says `rejected` at one or more of its commits. After 2 rejected records, a third run needs the word of the owner (SD941 with `approval = "branch"`, the item of a person in `next` with each mode) | | [diagnostics](diagnostics.md#the-stop-rule) |
| live section | A section of an accepted decision that can change without an amendment. The default is `Status` | | [config](config.md) |
| locked | The state of the text of an accepted decision outside its amendment, history and live sections. SD405 checks it | frozen | [diagnostics](diagnostics.md) |
| mixed root | A root with documents of more than one type. The place or the front matter gives the type of each document | | [types](types.md#place-gives-the-type) |
| moment | The point of a change that decides which rows of the class floor can apply. It is `code` when the diff has a path of the change outside its folder. Else it is `plan` when the change has a plan, and else `none`. The row `size` applies only at the moment `code` | | [commands](commands.md#the-moment) |
| `moves-to` | An edge of the layer graph: the text of the source layer matures into the target layer | | [concepts](concepts.md#layers-and-the-graph) |
| follow-up | An entry `[[follow-up]]` of an acceptance record: a short check by an agent that did not write the fix. A note follow-up checks the fix of a note, and a base follow-up checks a base edit. It binds the new tree of `paths`. It needs no full run | | [commands](commands.md#accept) |
| neutral form | The copies of the generated skills in `.agents/skills/`, which Codex and Gemini CLI read, next to the files of Claude Code in `.claude/skills/`. The key `[harness] agents-skills` turns it on. Each copy has the bytes of its file in `.claude/skills/` | | [agents](agents.md#the-copies-in-agentsskills) |
| note | A finding of an acceptance record that is no blocker: the fix can wait. A note never gives the result `rejected` | | [commands](commands.md#accept) |
| outline | The list of the definitions in a code file, each with its range of lines. `spec-dna outline` prints it. It finds each definition by a line rule, so a range can be wrong | | [commands](commands.md#outline) |
| owner role | A role name that a glob of `[owners]` gives to a path, such as `security-reviewer`. An acceptor entry of the record names it in `roles`, and SD933 needs it. It is no harness role | | [config](config.md#the-table-owners) |
| partial tag | A tag `covers: partial <doc-id>#<key>` in a test. It records that the test proves a part of a requirement. It is not evidence | | [config](config.md#a-partial-tag) |
| pass rate | The share of evals that pass | | [evals](evals.md) |
| pending | The layer of the top files `roadmap.md` and `questions.md` | | [concepts](concepts.md#layers-and-the-graph) |
| pin | The version of spec-dna in `spec-dna.toml` (`spec-dna = "<version>"`), with the sums of its binaries as an option | | [config](config.md#the-pin-comes-first) |
| plain stamp | The stamp that `spec-dna evidence stamp` writes, and each stamp of version 1: `kind plain`. It binds the bytes of a report to the code tree of the time of the stamp. It proves that someone stamped the report on this tree, not that the tests ran. It can hold the line `reused`, which gives SD622 | | [test-report](test-report.md#the-kinds-of-a-stamp) |
| playbook | The [AI-native SDLC playbook](https://claude.com/resources/articles/the-ai-native-sdlc-playbook), the source of the stage names and of the indicators of `stats --sdlc` | | [commands](commands.md#stats) |
| plan | `plan.md`: the approved plan of one change, with its files, order, risks and proof | | [change guide](guides/change.md) |
| procedure | A guide or a runbook, in `procedures/` | types `guide`, `runbook` | [types](types.md) |
| profile | A set of default severities of the diagnostic codes: `lite`, `standard` or `strict` | | [profiles](profiles.md) |
| proposal | The class that the class floor gives to a change: `small-fix`, `routine` or `higher-risk`. `classify` prints it. `next` and `status` show it for a change whose class is below it. It changes no file: a person changes the `class` of the intent | | [commands](commands.md#classify) |
| record | One line of JSON for each run of each arm of an eval run, with the 9 keys `skill`, `eval`, `run`, `arm`, `pass`, `cost`, `tokens`, `models` and `claude_code`. `eval records` writes it. It has no path and no text | | [evals](evals.md#the-records-of-a-release) |
| rename of the diff | A move of a document, a section, a requirement, a folder or a file that `check` reads from the base tree and the head tree. The budget comparison and SD405 accept the link destination of a rename | | [diagnostics](diagnostics.md#the-links-of-a-locked-text) |
| requirement | A list item with a bold key and a BCP 14 keyword, such as SHALL | | [concepts](concepts.md#ids-and-requirements) |
| requirement id | `<document id>#<key>`: the global form of a requirement | | [concepts](concepts.md#ids-and-requirements) |
| `requirements` | The type of a document that holds the requirements of one capability | type `spec` | [types](types.md) |
| research | Material that agents read only on request, in `research/` | types `note`, `reference` | [types](types.md) |
| `REVIEW.md` | The review policy of the repository, which a code review service reads | | [harness](harness.md) |
| return state | The last line of the report of a subagent, `State: <state>`, with one of 4 values. It is no input of a gate | | [harness](harness.md#return-states) |
| role | A job in the harness, such as `verifier`, with its model and its agent file. An entry of `[owners]` also gives a role name: see owner role | | [harness](harness.md#roles) |
| roll-up document | A `summary`, or a `system` or `product` document that has the field `rests-on`. It stores pins of the items below it. The chain is: the requirements, the summaries of the areas, `system`, then `product` | | [types](types.md#summary) |
| roll-up pin | One entry of `rests-on`: `<doc-id>#<key>@<16 hex>` for a requirement, or `<doc-id>@<16 hex>` for a document. It records the text that the author read. It is stale when that text changes (SD641). The pin of the version in `spec-dna.toml` is another term: see pin | | [types](types.md#the-field-rests-on-and-its-pins) |
| root | A folder that `spec-dna.toml` maps to document types. Document ids are relative to it | | [config](config.md) |
| `routine` | A change class with an intent and a plan. The agent approves the plan, when the owner says so | | [change guide](guides/change.md#choose-the-class) |
| rule | A project-wide requirement with a stable id, in `rules/` | type `invariant` | [types](types.md) |
| run stamp | The stamp that `spec-dna evidence run` writes: `kind run`, with the exit code and the command of the program. It proves that spec-dna started the program on one code tree, that the tree was the same at the end, and that a process wrote the report during the run. It does not prove that the program ran the tests | | [test-report](test-report.md#the-kinds-of-a-stamp) |
| search | `spec-dna context --query` with no target. It lists documents. It gives section text only for a rule or top file that matches | | [commands](commands.md#search-with-no-target) |
| section id | `<document id>#<heading slug>`: the unit that `context` gives to an agent | | [concepts](concepts.md#context) |
| short entry | The form of a rule or top file in `context` when the rules and top files are over their share of the budget: its id, its title, the line `not the text`, its headings and its title section, and its sections that match the query. Read the rest with `spec-dna show <id>` | | [commands](commands.md#the-short-entry) |
| skill | A `SKILL.md` folder that gives a procedure to the agent. `spec-dna skill show <name>` prints the text of a skill of the workflow pack | | [harness](harness.md) |
| skipped task | A task of a plan with the label `Skip:` and a reason. It is not needed. `next`, `status` and the counts treat it as closed, and `finish` leaves its hours out | | [types](types.md#tasks-of-a-plan) |
| slug | The name of a change or a document in an id, in lowercase words with hyphens, such as `sensor-timeout` | | [change guide](guides/change.md) |
| `small-fix` | A change class with no intent: a pull request only | | [change guide](guides/change.md#choose-the-class) |
| spec | `spec.md`: the delta, the interfaces, the decisions, the concerns and the open questions of one higher-risk change. It never holds the current truth | | [change guide](guides/change.md) |
| spike | A short piece of work that tries more than one way to build a change. Write one task for each way. After the spike, mark each task that is not needed as a skipped task | | [change guide](guides/change.md#a-spike) |
| stable layer | A layer of level 0, such as `rules` or `decisions`. The current truth is in stable layers | | [concepts](concepts.md#layers-and-the-graph) |
| stage | One of Plan, Design, Build, Test, Deploy and Closed. spec-dna derives the stage of a change from its files and git | | [change guide](guides/change.md) |
| stage skill | A skill that `next` names for a step of a change, for example `write-plan`. The workflow pack has 9 stage skills | | [harness](harness.md#the-workflow-pack-and-reviewmd) |
| started change | A change whose intent is `accepted`. It counts against `max-started`, and SD915 checks how its files leave the tree. To drop it, set the intent to `closed` | | [diagnostics](diagnostics.md#checks-of-the-change-lifecycle) |
| standard document | A document form that a team already knows, such as an ADR or a PRD | | [types](types.md) |
| subagent | An agent with its own context, which the main agent starts. The Claude Code adapter defines them in `.claude/agents/` | | [harness](harness.md) |
| subagent card | One fixed text of 800 bytes or fewer that the hook `subagent-card` adds to the context of each subagent. The team page prints it | | [harness](harness.md#spec-dna-hook-subagent-card) |
| summary | A document of the type `summary`: the short text of one area of the requirements, with the pins of the items that it rests on. It has no status and no required section. The gate checks its pins, not its meaning | | [types](types.md#summary) |
| system model | The architecture of a project as a LikeC4 model: `.c4` sources in `[system] model`. `spec-dna system build` exports them to a JSON file with a stamp, and `check` and `context` read that file. Optional: with no table `[system]`, there is no system model | | [the system model](guides/system-model.md) |
| task brief | The text that the main session writes for a subagent, with the lines `Task`, `Files`, `Out of scope`, `Read first` and `Done when`. It is not the brief of the acceptor | | [harness](harness.md#task-brief) |
| template | The text that `spec-dna new` writes for a new document | | [types](types.md#templates) |
| `terms` | The type of `terms.md`: a table of terms, meanings and forbidden synonyms. SD904 reads it | | [types](types.md) |
| tier change | The tier of `context` that serves the spec, the plan and the intent of each started change that names a path of the request. A started change has an `accepted` intent. The tier has at most a half of the budget, and it packs before the other sections | | [commands](commands.md#the-started-change-of-a-source-file) |
| top file | A document of a layer that has a fixed file name, such as `terms.md` or `roadmap.md` | | [types](types.md#place-gives-the-type) |
| type change | A change of the type of a document in force. SD205 accepts 2 sources only: `procedure` and `requirements` | | [diagnostics](diagnostics.md#a-type-change-that-sd205-accepts) |
| verdict | The result of the measure of a skill: `on`, `off` or `inconclusive`. `eval verdict` prints it, or `unmeasured` | | [evals](evals.md#the-verdict) |
| `verified-by` | A front matter field with the paths of the tests or verification records of a document | | [config](config.md#evidence) |
| `verifier` | The subagent that checks finished work. It runs the tests, reads the diff and reports each defect. It fixes nothing | role `reviewer` | [harness](harness.md#roles) |
| workflow pack | The set of 11 skills of spec-dna: `brainstorm`, `specify`, `clarify`, `write-plan`, `execute`, `tdd`, `review`, `verify`, `finish`, `debug` and `post-mortem`. `spec-dna skill list` shows which are on by default | | [harness](harness.md#the-workflow-pack-and-reviewmd) |

Next: [Document types](types.md).
