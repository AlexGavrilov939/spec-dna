# Configuration: `spec-dna.toml`

This page lets you look up each key of `spec-dna.toml`, its default and its meaning. The file is in the repository root. `spec-dna init` writes the first version of the file, and [schema/spec-dna.schema.json](../schema/spec-dna.schema.json) is its JSON Schema.

An unknown key is an error (exit code 3), so a typo cannot disable a rule without an error message. A key or a type name of 0.5 is also an error, and its message names the new name.

```toml
spec-dna = "0.12.0"              # required: the pinned version
profile = "standard"            # "lite", "standard" (default) or "strict"
# default: all 16
types = ["requirements", "decision", "rule", "procedure", "incident", "research"]
exclude = ["**/vendor/**"]      # repository globs that are never documents
self-urls = ["https://example.org/acme/specs/blob/*/"]  # URLs of this repository
# where `cargo install` gets spec-dna
install-source = "ssh://git@example.org/tools/spec-dna.git"
areas = ["valves", "sensors", "reports"]  # the folders of requirements/
# the language of the normative text: a BCP 47 tag (default "en")
language = "en"

[layers.intent]                 # one table for each layer (see "The table `layers`")
types = ["intent", "spec", "plan"]
moves-to = ["requirements", "decisions"]
keep = "until-finished"
context = "on-request"
max-started = 3

[layers.requirements]
types = ["requirements"]

[layers.decisions]
types = ["decision"]

[groups]                        # named sets of areas
operations = ["valves", "sensors"]

# optional: the release assets of the pin, and their SHA-256 sums
[spec-dna-sha256]
"spec-dna-0.12.0-x86_64-unknown-linux-gnu" = "<64 lowercase hexadecimal characters>"

[rules]                         # severity overrides (profiles.md)
drift = "error"                 # a rule group, or a code such as SD704

[change]                        # optional: without it the policy is "none"
# required in the table: "three-class", "two-class" or "none"
policy = "three-class"
gate = "block"                  # "block", "warn" or "off"
# a delta in these layers makes a change higher-risk (default)
high-risk-layers = ["interfaces", "rules"]
high-risk-paths = []            # globs from the repository root (default: none)
# a diff with more files or more lines gets a higher-risk proposal (default: none)
large-change = { files = 100, lines = 10000 }
# a change that edits a match gets a higher-risk proposal (default: none)
watch-paths = ["CONTRIBUTING.md"]
# documents that each change can edit (SD913) (default: none)
shared-paths = []
max-fanout = 8                  # documents that one change can touch before SD905 (default)
# "none", "higher-risk" or "all": the changes that need a record (default: by profile)
acceptance-for = "higher-risk"
# the acceptors that a higher-risk change needs, from 1 to 3 (default 1)
higher-risk-acceptors = 1
# the most bytes of an acceptance record, from 16384 to 65536 (default 16384)
max-record-bytes = 16384
# a spec lists the rules that the change must keep true (default: false)
invariants = false
# "base" or "branch": where an approval can be (default: "base")
approval = "base"
# the author e-mails of the approval commits, with approval = "branch"
approvers = []

[templates]
dir = ".spec-dna/templates"     # project templates (default); not a root

[evidence]
tests = ["tests/**", "**/*_test.go"]  # test files with `covers:` tags
# test reports that a tag needs (default: none, so a tag alone proves a requirement)
reports = ["reports/*.xml"]
# the passes of a case for the level `reliable`, from 2 to 20 (default 3)
# reliable-runs = 3
# the changes that need `reliable`: "none" (default), "higher-risk" or "all"; needs `reports`
# reliable-for = "higher-risk"

[evals]                         # optional: the agent evals (see "The table `evals`")
dir = "evals"                   # the folder of the evals (default "evals")
# the share of evals that must pass, from 0 to 1 (default 0.8)
min-pass-rate = 0.8
# the runs of an eval that sets no `runs`, from 1 to 100 (default 3)
runs = 3
max-total-usd = 20              # the maximum spend of `eval run`, above 0 (default 20)
# the free space that each run needs, in MiB; 0 turns the check off (default 2048)
min-free-mib = 2048

[system]                        # optional: the system model as a LikeC4 export (see "The table `system`")
model = "docs/system"           # the folder of the LikeC4 sources (default "docs/system")
likec4 = "1.62.0"               # the pinned version of LikeC4 (no default)
export = ".spec-dna/system.json"  # the JSON export; git does not track it (default)
ignore = []                     # globs of the code that the checks skip (default [])
tracked = false                 # true: git tracks the export and its stamp (default false)

[[roots]]                       # required: one table per document root
path = "docs"
# one type of a root (not intent, spec or plan), or "mixed" (default)
type = "mixed"
# mixed root: the type of a document with no `type` and no type from its place (no default)
default-type = "requirements"
status = "draft"                # the status of a default-type document with no `status`
exclude = ["drafts/**"]         # globs relative to the root
legacy-ids = ["ADR-{n}", { alias = "KEP-{n}", file = "{n}-*" }]
legacy-keys = ["R-{n}"]
status-map = { released = "active", wip = "draft" }            # legacy status words
required-sections = { decision = ["Decision Outcome", "Decision"], incident = [["Summary"], ["Root cause"]] }
amendment-sections = { decision = ["Amendments", "Nachtrag"] }  # amendment headings
# history headings
history-sections = { procedure = ["Iteration log"], decision = ["Discussion"] }
# sections with a row per requirement
companion-sections = { requirements = ["Coverage table"] }
# sections that change in place; the default is Status
live-sections = { decision = ["Status", "Progress"] }
enforce-budgets = true          # false: the hard budget gives warnings only
profile = "lite"                # the profile of this root
rules = { lint = "off" }        # severity overrides for this root

[budgets]
# characters that a document over its hard budget can grow in one change
growth = 4000
# characters that the amendment sections of an accepted decision can grow by
# with no part in a budget comparison (no default)
amendment-growth = 4000

[budgets.requirements]          # characters of body text, per type
soft = 10000
hard = 20000

# characters of the documents of an area (SD705 to SD707); no table, no area budget
[budgets.area]
soft = 60000
hard = 120000

[lint]
max-words = 30                  # the word limit of a requirement sentence, before a warning
# the phrases of SD903; they replace the default phrases
history-terms = ["formerly", "vormals"]

[context]
budget = 8000                   # default character budget of `spec-dna context`

[repos]
platform = "https://example.org/platform.git"   # alias for `platform:<namespace>/<slug>`

[conventions]                   # sections that state the project conventions, per type
interface = ["docs/README.md#interface-changes"]
decision = ["docs/adr/README.md#how-to-amend"]

[harness]                       # the agent harness (docs/harness.md)
level = "lean"                  # required in the table: "none", "lean" or "full"
deny = ["NotebookEdit"]         # tools that no generated agent gets (default [])
context-meter = [300000, 600000]  # context sizes of the main session for the hook; [] = off
subagent-meter = 250000         # context size of a subagent for the hook; 0 = off
# agents that a workflow can start before the hook asks; 0 = off
fanout-cap = 10
# the skills to write (default [])
skills = ["brainstorm", "specify", "clarify", "write-plan", "review", "finish", "post-mortem"]
review-md = true                # write REVIEW.md (default false)
# also write the skills into .agents/skills/ (no key = no copy)
agents-skills = true
protect-tests = "fix-branches"  # "fix-branches", "always" or "off" (default "off")
# the hook `protect-approvals` denies an approval by an agent (default false)
protect-approvals = true
# the hooks `subagent-card` and `return-state` (no key = off)
subagent-card = true
# failed fixes of one command before the hook `fix-limit` speaks; 0 or no key = off
fix-limit = 3
card-agents = ["spec-dna"]      # the agents that get the card; no key = ["*"] (each agent)
# your 4 state lines; [] = off; no key = the 4 lines `State: ...`
# return-states = ["Done", "Done with notes", "Needs info", "Stuck"]

[harness.roles]                 # a role that is not here takes its default
orchestrator = { claude-code = "opus", effort = "xhigh", fallback = ["opus", "sonnet"] }
verifier = { claude-code = "opus", effort = "high" }
# only with the skill `review`; no role in `lite`
acceptor = { claude-code = "opus", effort = "high" }
researcher = { claude-code = "haiku", effort = "high" }
helper = { claude-code = "haiku" }
# The entry `advisor` ended in 0.11.0. A file that has it gets SD508 only if it names a model. See below.

[harness.efforts]               # the effort for each model, after a /model selection
sonnet = "high"
```

## Keys

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `spec-dna` | string | required | The pinned version. The item `spec-dna` under "Details of keys" says what a binary of a different version does. To move the pin, run `spec-dna upgrade`. |
| `spec-dna-sha256` | table | none | The SHA-256 sums of the release assets of the pin. Each key is an asset name: `spec-dna-<version>-<target>`, with the suffix `.exe` for a Windows target. Each value is its sum. See [The table `spec-dna-sha256`](#the-table-spec-dna-sha256). |
| `profile` | string | `"standard"` | The default severity of each diagnostic code: `"lite"`, `"standard"` or `"strict"`. [docs/profiles.md](profiles.md) gives the table. |
| `rules` | table | `{}` | Severity overrides for every root. A key is a rule group or a code (`SD704`). A value is `"off"`, `"warning"` or `"error"`. A code rule has priority over a group rule. The item `rules` under "Details of keys" gives the groups and their codes. |
| `language` | string | `"en"` | The language of the normative text: a BCP 47 language tag, such as `en`, `en-GB` or `de`. It is a top-level key only. The item `language` under "Details of keys" gives the form of a tag and its effect. |
| `change` | table | none | The change process. See [The table `change`](#the-table-change). |
| `change.policy` | string | required in the table | `"three-class"`, `"two-class"` or `"none"`. Without the `[change]` table the policy is `"none"`. With `"none"`, the codes SD905 and SD910 to SD926 are off, and no rule can enable them. |
| `change.gate` | string | none | `"block"`, `"warn"` or `"off"`. It sets the severity of SD910: error, warning or off. Without the key, SD910 takes the severity of the profile. A rule of `[rules]` for SD910 has priority. |
| `change.high-risk-layers` | array of strings | `["interfaces", "rules"]`, without the names that the graph does not have | The layers whose documents make a change higher-risk. Each name must be a layer of the graph, or the exit code is 3. |
| `change.high-risk-paths` | array of strings | `[]` | Globs from the repository root. A path that matches one of them makes a change higher-risk. A glob is not empty, is not absolute, and has no `.` or `..` segment. |
| `change.shared-paths` | array of strings | `[]` | Globs from the repository root, in the form of `high-risk-paths`. They name the documents that each change can edit, such as a roadmap or a list of open questions. SD913 does not report a path that matches one of them. The item `shared-paths` under "The table `change`" gives more rules. |
| `change.free-task-fields` | array of strings | `[]` | Labels of task fields, such as `State:`, whose edit SD943 does not report in an approved plan, as for `Actual:` and `Skip:`. A label has no white space and ends with `:`. A label counts only if the base tree lists it too. `Files:`, `Verify:`, `Hours:` and `By:` are an error (exit code 3). The item `free-task-fields` under "The table `change`" gives more rules. |
| `change.large-change` | table | none | A change with a diff above this size gets the proposal `higher-risk` (the row `size`). The form is `{ files = <n>, lines = <n> }`. Both keys are necessary, and each value is an integer from 1 to 1000000, or the exit code is 3. With no key, the row never applies. See [The class floor](#the-class-floor). |
| `change.watch-paths` | array of strings | `[]` | Globs from the repository root, in the form of `high-risk-paths`. A match in the diff of a change of the branch gives the proposal `higher-risk` (the row `watch`). At the moment `plan`, an item of `Files` that matches also gives it. With no key, the row never applies. See [The class floor](#the-class-floor). |
| `change.max-fanout` | integer | `8` | The most requirement documents that one change can touch before SD905. |
| `change.max-task-files` | integer | `3` | The most paths that one task of an approved plan lists in its label `Files:` before SD924. An integer from 1 to 20, or the exit code is 3. |
| `change.acceptance-for` | string | `"all"` in `strict`; `"higher-risk"` in `standard` and `lite` | The changes that need an acceptance record: `"none"`, `"higher-risk"` or `"all"`. Another value is exit code 3. The profile gives the default at run time, and `init` writes nothing. A key in the file replaces the default. See [the acceptance record](#the-acceptance-record). |
| `change.higher-risk-acceptors` | integer | `1` | The acceptor entries that the acceptance record of a `higher-risk` change needs (SD933). An integer from 1 to 3, or the exit code is 3. A `routine` change needs 1 entry. `init` writes `2` in the profile `strict`. See [the acceptance record](#the-acceptance-record). |
| `change.max-record-bytes` | integer | `16384` | The most bytes of an acceptance record in the folder of a change (SD928, `accept` and its brief). An integer from 16,384 to 65,536, or the exit code is 3. See [the acceptance record](#the-acceptance-record). |
| `change.invariants` | boolean | `false` | Enables the invariants of a spec ([types.md](types.md#invariants)). Without the key, a section `Invariants` is plain text. `init` writes `true` in the profile `strict`. The item `invariants` in [the acceptance record](#the-acceptance-record) gives the rules. |
| `change.base` | string | none | The name of a local branch, such as `"main"`. It is the base of the change checks when `--base` and `origin/HEAD` give none, as in a repository with no remote. A bad name is exit code 3. The item `base` under "The table `change`" gives the rules of a name. |
| `change.approval` | string | `"base"` | `"base"` or `"branch"`. With `"branch"`, an approval commit of an approver in the branch also counts, if it comes before the work that it approves. It needs a full git history and a `change.approvers` that is not empty. With `profile = "strict"` it is an error (exit code 3): `strict` reads the approvals of the base only. |
| `change.approvers` | array of strings | none | The author e-mails of the approval commits that count with `approval = "branch"`. The comparison ignores case. An item is an e-mail: it is not empty, has no `*` and has an `@`. With `approval = "branch"` the list is not empty, or the exit code is 3. |
| `owners` | table | `{}` | The agent roles that must review a change that edits a path. See [The table `owners`](#the-table-owners). |
| `owners."<glob>"` | list of strings | none | The role names for the glob. A glob has the form of `change.high-risk-paths`. A role name is `[a-z][a-z0-9-]*` with 40 characters or fewer. An entry `@<login>` or an e-mail names a person: it gives a warning and has no effect in 0.8.0. Each other entry gives exit code 3. |
| `types` | list of strings | all types | The document types of the project. A document of another type is an error (SD303), and `spec-dna new` does not accept it. |
| `areas` | list of strings | `[]` | The areas of the project: the names of the folders of `requirements/`. The section "Areas and groups" gives the rules of a name. |
| `groups` | table | `{}` | Named sets of areas. A key is a group name. A value is a list of areas. Each area must be in `areas`, or the file is an error (exit code 3). An area can be in more than one group. |
| `layers` | table | the default graph | The layer graph: one table for each layer. A project with no `[layers]` table gets the [default graph](#default-graph) without the layer `summaries`. See [The table `layers`](#the-table-layers). |
| `layers.<name>.types` | list of strings | `[]` | The document types of the layer. A type is in one layer at most. |
| `layers.<name>.dir` | string | the name of the layer | The folder of the layer, relative to the root. No 2 layers have the same folder. |
| `layers.<name>.files` | list of strings | `[]` | The top files of the layer, relative to the root, such as `["terms.md"]`. An entry has no `..`, no `/` at the start, no `\` and no `:`. A layer with `files` has no `dir`, and no 2 layers have the same file. |
| `layers.<name>.paths` | list of globs | `[]` | Globs, relative to the root. A document that matches belongs to this layer, also when its type is in another layer. The first layer in the file that matches wins. |
| `layers.<name>.moves-to` | list of strings | `[]` | The layers that the text of this layer matures into. Each name is a layer of `[layers]`. The edges have no cycle. |
| `layers.<name>.linked-from` | list of strings | `[]` | The layers that can link to this layer, although they are more stable than it. Each name is a layer of `[layers]`. |
| `layers.<name>.keep` | string | `"forever"` | `"forever"` or `"until-finished"`. In an `until-finished` layer, a deleted document gives no SD202. |
| `layers.<name>.context` | string | `"always"` | `"always"` or `"on-request"`. |
| `layers.<name>.max-docs` | integer | none | The most documents in the layer. |
| `layers.<name>.max-chars` | integer | none | The most body characters in the layer. |
| `layers.<name>.max-started` | integer | none | The most started changes. |
| `layers.<name>.stale-days` | integer | none | The days without a commit before a change is stale. |
| `layers.<name>.rolls-up` | list of strings | the layer of the type `requirements` | Only on the layer of the type `summary`: the source layers of the summaries. Each name is a layer that has the type `requirements`, `interface`, `rule`, `decision` or `research`. See [The key `rolls-up`](#the-key-rolls-up). `init` writes no key. |
| `evidence.tests` | list of globs | the default test paths | The files where `check` reads `covers: <doc-id>#<key>` tags. The default covers `**/tests/**`, `**/test/**`, `**/__tests__/**` and test file names such as `*_test.*`, `test_*.*`, `*.test.*`, `*.spec.*`, `*Test.*` and `*_spec.*`. An empty list disables the tags. |
| `evidence.reports` | list of globs | `[]` | The test report files, as globs from the repository root. Empty: the test reports are off, and a tag alone proves a requirement. With a list, `spec-dna evidence stamp` stamps the reports, and `check --reports` and `finish` read them ([Test reports](#test-reports)). `init` writes `reports = []` with a comment in `standard` and `strict`, and no key in `lite`. |
| `evidence.tree-exclude` | list of globs | `["**/*.md", "**/*.markdown"]` | The paths that the code tree leaves out, so that an edit of them does not make a report stale. A list replaces the default. A project whose Markdown files are code sets its own list. |
| `evidence.scope` | list of tables | none | Gives the reports of a glob the paths that they depend on. Each table has the keys `reports` and `paths`, both lists of globs. The stamp of such a report holds the hash of those paths only, so an edit outside them leaves it fresh. A report that no table matches depends on the whole code tree. See [The table `[[evidence.scope]]`](#the-table-evidencescope). `init` writes no table, and `init --reconfigure` keeps the tables. |
| `evidence.reliable-runs` | integer from 2 to 20 | `3` | The passes of each bound test case that the level `reliable` needs, in the reports of one code tree ([Proof levels and the proof debt](#proof-levels-and-the-proof-debt)). An integer outside the range is an error (exit code 3). `init` writes no key. |
| `evidence.reliable-for` | `"none"`, `"higher-risk"` or `"all"` | `"none"` | The changes whose requirements need the level `reliable` at `finish` (SD620): none, the changes of the class `higher-risk`, or each change. A value other than `"none"` needs `evidence.reports`. Without it, the configuration is an error (exit code 3). `init` writes `# reliable-for = "higher-risk"` as a comment in `strict`, and nothing in `standard` and `lite`. |
| `exclude` | list of globs | `[]` | Repository paths that are not documents. A link to such a path still resolves as a file. |
| `self-urls` | list of strings | `[]` | URL prefixes that point to this repository, such as its web view. A link that starts with one of these prefixes resolves as a path from the repository root. Each prefix is an `http` or `https` URL that ends in `/`. A `*` matches one full path segment, such as a branch. |
| `install-source` | string | the public repository | The git source of spec-dna for `cargo install --git`. The value is a URL without spaces, such as `file:///srv/git/spec-dna` or `ssh://git@host/team/spec-dna.git`. The message of a version mismatch gives the install command with this source. Set it when the project installs spec-dna from a local or private clone. |
| `roots` | list of tables | required | The document roots. A path belongs to the deepest root that contains it. |
| `roots.path` | string | required | The directory, relative to the repository root. `.` means the whole repository. |
| `roots.type` | string | `mixed` | The type of every document in the root, or `mixed`. The value is a type of [docs/types.md](types.md), but not `intent`, `spec` or `plan`. These 3 types are valid only in the `intent` layer, so a root of one of them is an error (exit code 3). In a mixed root, the front matter and the place of a document give its type ([Place gives the type](types.md#place-gives-the-type)). |
| `roots.default-type` | string | none | For a mixed root: the type of a document that has no `type` field and a place that gives no type. The value is a type of a root, but not `intent`, `spec` or `plan`. Without it, such a document gives SD303. |
| `roots.status` | string | none | The status of a default-type document that has no `status` field. The value must be a status of that type, so the root needs a `default-type` or one type. |
| `roots.exclude` | list of globs | `[]` | Paths, relative to the root, that are not documents. |
| `roots.legacy-ids` | list | `[]` | Patterns that make aliases from the names of files. A string `ADR-{n}` makes the alias `ADR-{n}` from a slug that starts with it. In a table, `file` sets the slug pattern. |
| `roots.legacy-keys` | list | `[]` | Patterns of requirement keys that spec-dna keeps as they are, such as `R-{n}`. For a legacy key, the colon after the bold key is optional. See [Legacy keys](#legacy-keys). |
| `roots.status-map` | table | `{}` | Legacy status words and the status that each word maps to, such as `released = "active"`. The file keeps its word. Every rule reads the mapped status. A word applies only to a document whose type does not allow that word. The target must be a status of the type of the root (in a mixed root, a status of any type). |
| `roots.required-sections` | table | see [docs/types.md](types.md) | For each type, its required sections, in any language. See [Required sections](#required-sections). |
| `roots.amendment-sections` | table | `{ decision = ["Amendments"] }` | For each type, the names of its amendment sections, in any language. See [Amendment sections](#amendment-sections). |
| `roots.history-sections` | table | `{}` | For each type, the names of its history sections, such as `Iteration log`, `Discussion` or `Superseded notes`. They match as amendment sections do. `spec-dna history <id>` moves them, and the amendment sections of a decision, into a `research` document. In a decision, a history section is not locked text. |
| `roots.companion-sections` | table | `{}` | For each type, the names of the sections that belong to the requirements, such as a coverage table or an evidence table. The item `roots.companion-sections` under "Details of keys" gives the rules. |
| `roots.live-sections` | table | `{ decision = ["Status"] }` | For each type, the names of its live sections, such as `Status` or `Progress`, in any language. A live section records a current state, so its text can change in place. The item `roots.live-sections` under "Details of keys" gives the rules. |
| `roots.enforce-budgets` | boolean | `true` | If `false`, a document over its hard budget gives the warning SD704 and never the error SD702. |
| `roots.profile` | string | the project profile | The profile of the documents of this root. |
| `roots.rules` | table | `{}` | Severity overrides for this root, with the keys of `rules`. They have priority over `[rules]` and over every profile. |
| `roots.lint-severity` | string | none | The key of 0.1 for the rule `lint` of this root (SD801 to SD805). `roots.rules` has priority over it. |
| `roots.drift-severity` | string | none | The key of 0.1 for the rule `drift` of this root (SD606, SD607). `roots.rules` has priority over it. |
| `budgets.<type>` | table | see below | The `soft` and `hard` character budgets. |
| `budgets.area` | table | none | The `soft` and `hard` character budgets of an area. With no table, no area has a budget. A field of 0, or an absent field, means no budget of that kind. See [Area budget](#area-budget). |
| `budgets.growth` | integer | `4000` | The number of characters that a document over its hard budget in the base can grow in one change. Growth up to this number gives a warning (SD703), not an error (SD702). The default of 4,000 characters is about the size of one amendment. |
| `budgets.amendment-growth` | integer | none | For an accepted decision, the number of characters that its amendment sections can grow by with no part in a budget comparison. With no key, they count as other text. See [The comparison with the base](#the-comparison-with-the-base). |
| `lint.history-terms` | list of strings | `"previously"`, `"formerly"`, `"no longer"`, `"used to"`, `"was changed"`, `"before this change"`, `"after this change"` | The phrases that SD903 reports in a requirement. A list replaces the default phrases. An empty list means no phrase: SD903 then reports only dates, `round <n>` and `iteration <n>`. A phrase is not blank, and no phrase is listed twice. |
| `lint.max-words` | integer | `30` | The word limit of a requirement sentence. A longer sentence gives a `sentence-length` warning. |
| `context.budget` | integer | `8000` | The default budget of `spec-dna context`, in characters. Each later request of an agent carries the output again, so the default is small. |
| `repos` | table | `{}` | Aliases of other repositories. A reference into one of them is a warning until pinned indexes exist. |
| `templates.dir` | string | `.spec-dna/templates` | The folder of the project templates, relative to the repository root. A file `<name>.md` in it is a template for `spec-dna new --template <name>`. See [The table `templates`](#the-table-templates). The folder is never part of a root. |
| `evals` | table | none | The agent evals. No table means no evals. See [The table `evals`](#the-table-evals). |
| `evals.dir` | string | `evals` | The folder of the evals, relative to the repository root. The rules are those of `templates.dir`. The folder cannot be the folder of `templates.dir`, hold it or be inside it. The folder is never part of a root. |
| `evals.min-pass-rate` | number | `0.8` | The share of evals that must pass, from 0 to 1. The integers 0 and 1 are valid. |
| `evals.runs` | integer | `3` | The runs of an eval that sets no `runs`, from 1 to 100. |
| `evals.max-total-usd` | number | `20` | The maximum spend of `eval run`, in USD. A number above 0. |
| `evals.min-free-mib` | integer | `2048` | The free space, in MiB, that each run of `eval run` needs. An integer of 0 or more. `0` turns the check off. `init` does not write the key for a new project. `init --reconfigure` keeps a value that is not the default. See [evals.md](evals.md#free-space). |
| `system` | table | none | The system model as a LikeC4 export. No table means no system model. See [The table `system`](#the-table-system). |
| `system.model` | string | `docs/system` | The folder of the LikeC4 sources, relative to the repository root. The rules are those of `templates.dir`. |
| `system.likec4` | string | none | The pinned version of LikeC4, such as `1.62.0`. It starts with a digit and has only letters, digits, `.`, `+` and `-`. Without it, `system build` stops with exit code 3. `init` writes no key. |
| `system.export` | string | `.spec-dna/system.json` | The path of the JSON export, relative to the repository root. The stamp is `<export>.stamp`. The rules of the path are those of `templates.dir`. With `tracked` absent or `false`, git must not track the export or the stamp. |
| `system.ignore` | list of globs | `[]` | Globs from the repository root, in the form of `change.high-risk-paths`. SD653 skips each code file that a glob matches. A name of a folder matches each file below it. |
| `conventions` | table | `{}` | For each type, pointers to the sections of project documents that state the conventions for documents of that type. See [Conventions](#conventions). |
| `harness` | table | none | The agent harness. No table is the same as level `none`. See [The table `harness`](#the-table-harness). |
| `harness.level` | string | required in the table | `none` installs nothing. `lean` installs the orchestrator, the verifier, the researcher and the helper. It installs the acceptor when `skills` has `review`, but the profile `lite` has no acceptor. `full` also installs the implementer and the code-simplifier. With `none`, spec-dna reads the other keys and ignores them. |
| `harness.deny` | list of strings | `[]` | Claude Code adapter. Tool names. spec-dna removes each one from the `tools` list of every generated agent, and adds it to `permissions.deny` of `.claude/settings.json`. A rule for the whole tool, `<Tool>(*)` or `<Tool>(**)`, counts as the tool name. A list that removes each tool of a generated agent is an error that names the agent. |
| `harness.context-meter` | list of integers | `[300000, 600000]` | The context sizes, in tokens, at which the hook `context-meter` tells the main session its size. The values are greater than 0 and in ascending order. `[]` disables the main-session meter. |
| `harness.subagent-meter` | integer | `250000` | The context size of a subagent, in tokens, for the same hook. `0` disables it. |
| `harness.fanout-cap` | integer | `10` | The number of agents that a workflow can start before the hook `fanout-cap` asks the person. `0` disables the hook. |
| `harness.skills` | list of strings | `[]` | The skills of the workflow pack that `init` writes. With `none`, spec-dna reads the key and ignores it. The item `harness.skills` under "The table `harness`" gives the names and the rules. |
| `harness.review-md` | boolean | `false` | `true`: `init` writes `REVIEW.md`, the review policy. With `none`, spec-dna reads the key and ignores it. |
| `harness.agents-skills` | boolean | none | Writes copies of the skills into `.agents/skills/`, which Codex and Gemini CLI read. A value that is not a boolean gives exit code 3. The item `harness.agents-skills` under "The table `harness`" gives the effect of each value. [agents.md](agents.md#the-copies-in-agentsskills) gives the rules and the limit. |
| `harness.protect-tests` | string | `"off"` | It selects when the hook `protect-tests` asks the person before an edit of a test file that git tracks. The values are `"fix-branches"` (on a branch whose name starts with `fix/`), `"always"` and `"off"`. The test files are the globs of `[evidence] tests`. With `none`, spec-dna reads the key and ignores it. |
| `harness.protect-approvals` | boolean | `false` | `true`: the harness writes the hook `protect-approvals`. The hook denies a `Bash` call that runs `spec-dna approve`. It also denies a `git commit` that sets the status of an artifact of a change to its approval value ([harness.md](harness.md#spec-dna-hook-protect-approvals)). `init` writes `true` for `strict`, and it keeps the key of a file that has it. The hook needs a layer of the type `intent`. With `none`, spec-dna reads the key and ignores it. |
| `harness.subagent-card` | boolean | none | `true`: the harness writes the hooks [`subagent-card`](harness.md#spec-dna-hook-subagent-card) and [`return-state`](harness.md#spec-dna-hook-return-state), and the section "Subagent card" of the team page. A file with no key has the effect of `false`. With `none`, spec-dna reads the key and ignores it. The item `harness.subagent-card` under "The table `harness`" says what `init` writes. |
| `harness.card-agents` | array of strings | none | The agents that get the card of `subagent-card` and the check of `return-state`. A file with no key has the effect of `["*"]`. The item `harness.card-agents` under "The table `harness`" gives the entries. |
| `harness.return-states` | array of strings | none | The 4 lines of the [return states](harness.md#return-states), in the order of their meanings: complete, complete with concerns, needs context, blocked. A file with no key has the 4 lines of 0.8.1. The item `harness.return-states` under "The table `harness`" gives the rules. |
| `harness.fix-limit` | integer | none | A number above `0` writes the hook [`fix-limit`](harness.md#spec-dna-hook-fix-limit): after that number of failed fixes of one shell command, the hook tells the agent to stop. `0` writes no hook. A file with no key has the effect of `0`. With `none`, spec-dna reads the key and ignores it. The item `harness.fix-limit` under "The table `harness`" says what `init` writes. |
| `harness.roles.<role>` | table | the default of the role | The model and the effort of a role. See [The table `harness`](#the-table-harness). |
| `harness.efforts` | table | `{ sonnet = "high" }` | Claude Code adapter. The effort for each model alias or model id. Claude Code uses it when the person selects another model with `/model`. A value is `low`, `medium`, `high`, `xhigh` or `inherit`. A table in the file replaces the default. The effort of the orchestrator applies to its own model, so an entry for the main model has no effect, and `init` prints a warning. |

## Details of keys

This section gives the details of the keys that need more than a table cell.

**`spec-dna`.** If the binary has a different version, some commands do not run. These commands are `check`, `classify`, `finish`, `accept`, `approve`, `refresh`, `evidence stamp`, `evidence run`, `system build`, `eval run`, `import`, `adopt`, `init`, `status` and `next`. They print the install command and exit with code 3. The other commands print a warning.

Each command but `upgrade`, `hook`, `outline`, `skill show`, `eval records` and `eval verdict --release` runs the binary of the pin instead, when each of these is true ([Keep 2 versions](guides/upgrade.md#keep-2-versions)):

- The pin is 0.8.0 or later.
- The pin is older than the binary.
- The binary of the pin is installed in `<versions>/<pin>/bin/`.

In the checkout of spec-dna itself (a tree binary), SD503 does not count a change of the pin line. See [the tree binary](diagnostics.md#files-that-sd503-counts).

**`rules`.** The rule groups are `references`, `ids`, `budgets`, `area-budget`, `drift`, `evidence`, `reports`, `proof`, `acceptance`, `rollup`, `lint`, `layers`, `changes` and `system`. The codes of some groups are:

- `evidence`: SD103, SD105 and SD608
- `reports`: SD613 to SD617, SD621 to SD624, SD626 and SD944
- `proof`: SD618 to SD620
- `acceptance`: SD927 to SD942
- `rollup`: SD641 to SD649
- `area-budget`: SD705 to SD707
- `layers`: SD901 to SD904 and SD907
- `changes`: SD905 and SD910 to SD926
- `system`: SD651 to SD655

Some rules do not change other groups:

- A rule for the group `budgets` does not change the groups `rollup` and `area-budget`.
- No rule for the group `evidence` changes the groups `reports` and `proof`.
- No rule for the group `changes` changes the group `acceptance`.

A rule for the group `reports`, or for SD624, can lower the severity of a failed bound test case (SD624). When `spec-dna.toml` changes and the pin does not, `check` reads the base with the rules of the base. Thus a rule that enables a finding makes the finding new ([the gate](diagnostics.md#the-gate)). The word `rules` in `[layers.rules]` is a layer name, not the `[rules]` table: the key path shows which one.

**`language`.** A tag has this form:

- a primary subtag of 2 or 3 letters
- then subtags of 1 to 8 letters or digits
- a `-` between 2 subtags

spec-dna does not check a tag against the language registry. A tag in another form, such as `english`, `en_GB` or `x-private`, is an error (exit code 3). The primary subtag `en` (in any case) means English. Another primary subtag disables the checks that read English word lists (SD801 to SD805 and SD904).

**`roots.companion-sections`.**

- A table row of such a section belongs to the requirement keys in its first cell.
- A list item belongs to the keys in its lead.
- When `mv` moves requirements, their rows move with them. The rows go into the section of the destination that matches the same name, or into a new section.
- If a row has a key that moves and a key that stays, `mv` stops and changes nothing.

**`roots.live-sections`.**

- A list for a type replaces the default of that type, so `{ decision = [] }` disables it.
- The names match as the names of amendment sections do.
- In a decision, a live section is not locked text. New text in it gives no SD605.
- `mv` and `history` do not move it.

### Legacy keys

For a legacy key, the colon after the bold key is optional. These 4 forms are requirements:

- `- **R-12** sentence`
- `- **R-12**: sentence`
- `- **R-12:** sentence`
- `- **R-12.** sentence`

A `requirements`, `interface` or `rule` document gets SD806 in either of these cases:

- It has tokens that match a pattern, but no recognized requirement.
- A list item or a table row starts with a token that matches a pattern, and no recognized requirement of the document has that key.

### Required sections

The value of a type is a list of headings, or a list of such lists:

- A list of headings is one section with alternative headings.
- A list of lists is several sections.

A document of that type needs one heading of each list (SD305). The comparison ignores case. A value replaces the default of its type. An empty list removes the requirement. For a decision, `context` serves the first required section as the summary.

The defaults are:

- decision: `["Decision Outcome", "Decision"]`
- rule: `["Rules"]`
- incident: `[["Summary"], ["Root cause"]]`
- intent: `["Intent", "Problem", "Summary"]`
- spec: `["Delta"]`
- plan: `["Files"]`

### Amendment sections

The value of a type is the list of the names of its amendment sections, in any language. A heading of level 2 or more starts an amendment section in one of these cases:

- The heading is a name.
- The heading starts with a name and a character that is not a letter or a digit.

For example, `## Nachtrag 2026-01-02: TTL` matches `Nachtrag`, and `## Nachtragsplan` does not. The comparison ignores case. The section continues to the next heading of the same or a higher level. A list replaces the default of its type.

After a decision is accepted, the text outside its amendment sections is locked (SD405). New amendment text that states an outcome gives SD605. For a decision, `context` serves the amendment sections with the outcome.

### Conventions

The value of a type is a list of pointers. Each pointer names a section of a project document that states the conventions for documents of that type. An example of a convention is "an interface change needs a dated amendment and a new `version` value".

- A pointer is a document id or a path, with an optional `#<anchor>`. Without an anchor, it names the whole document.
- A path can also name a Markdown file that is not a document. Examples are a file outside every root, and a file that an `exclude` glob removes, such as a `README.md`. No check, budget or id applies to such a file. spec-dna reads it only for the conventions.
- A pointer gives SD106 if it names no document, no file of the git tree or no section. A file that git ignores is not in the tree. With `--base`, a file that git does not track is not in the tree. Also, spec-dna does not read a symlink whose target is outside the repository.

When a target of `context` is a document of that type, `context` serves these sections first. The sections of files that are not documents come before the sections of documents (`"type": "file"` in `--json`). `show --conventions <type>` prints the sections. `show <path>#<anchor>` prints one section of such a file.

## The table `layers`

A layer is a named set of documents. The table `[layers.<name>]` gives its keys. The name has only letters, digits, `-` and `_`. The file order of the tables is the order of the layers.

Write each layer as a table (`[layers.intent]`), as dotted keys (`layers.intent.keep = "forever"`) or as an inline table. The order is the same in each form. `spec-dna layer add` adds a layer to the file, and `spec-dna layer list` shows the layers ([commands.md](commands.md#layer)).

The graph has these rules. A break of a rule is a configuration error (exit code 3), and the message names the key:

- The `moves-to` edges have no cycle.
- A type is in one layer at most.
- Each name in `moves-to` and in `linked-from` is a layer of `[layers]`.
- A layer has `files` or `dir`, not both.
- An entry of `files` is a relative path inside the root, and no 2 layers have the same file.
- No 2 layers have the same folder. A layer with no `dir` has the folder of its name.
- A layer has only the keys of the table above.
- The key `rolls-up` is only on a layer that has the type `summary` ([The key `rolls-up`](#the-key-rolls-up)).

The layers also give the place of a document: its type, if the front matter has no `type`. [Place gives the type](types.md#place-gives-the-type) has the rule. A mixed root with `[layers]` needs a layer for each type that its documents have. A document of a type that no layer has gives SD303, and the message says to run `spec-dna layer add`.

The level of a layer is the number of edges on its longest `moves-to` path to a layer with no edge out. A layer with no edge in or out has level 0. Level 0 is the most stable. The file has no level key. A layer X is more stable than a layer Y if X is reachable from Y by `moves-to` edges.

A document belongs to the first layer in the file whose `paths` match it. If no `paths` match, it belongs to the layer that has its type. `spec-dna layer list` shows which rule put each document in its layer: `paths`, `files` (a top file of the layer of its type) or `type`.

A project with no `[layers]` table gets the [default graph](#default-graph) without the layer `summaries`. Reason: a project of 0.7.1 can have a folder `summaries/` with documents of another type, and a new place type would change their type. `spec-dna layer add summaries` adds the layer.

If the project sets `types`, the graph keeps only the layers that hold one of these types. It drops the edges to the other layers. A project with a `[layers]` table gets only the layers that it writes. A project with a `[layers]` table and a `summary` document, but with no layer that has the type, gets SD303, and the message names `spec-dna layer add summaries`.

### The key `rolls-up`

The key `rolls-up` is a list of layer names. It is only on the layer that has the type `summary`. It names the source layers of the summaries: the layers whose documents a summary can pin ([Summary](types.md#summary)). With no key, the only source layer is the layer that has the type `requirements`, and the roll-up gives the result of 0.8.0.

```toml
[layers.summaries]
types = ["summary"]
rolls-up = ["requirements", "interfaces", "decisions", "research"]
```

These break the rules of the key. Each one is a configuration error (exit code 3), and the message names the key:

- The key is on a layer that has no type `summary`.
- A name is not a layer of `[layers]`.
- A named layer has none of the types `requirements`, `interface`, `rule`, `decision` and `research`.
- The folder of a source layer is inside the folder of another source layer. `requirements` and `requirements/interfaces` are an example. `requirements` and `requirements-api` are not.

An empty list is valid: the summaries then have no source layer.

A project enables the key by hand, because `init` writes no key. A project that enables it rewrites its summaries once. The new items make each summary stale, and `refresh` refuses a summary whose text is the text of the base. Thus do these steps:

1. Edit the text of each summary to cover the new items.
2. Run `spec-dna refresh <id>` (or `spec-dna refresh --all` after the edits).

To write the pins with no edit, run `spec-dna refresh <id> --holds` for each summary. With that flag, you claim that the text still holds, and SD645 shows the claim. `refresh --all` takes no `--holds`. Each pin adds about 60 bytes to the front matter of a summary, and no byte goes into `context`.

### Keep and context

`keep` sets what happens to a document of the layer:

- `keep = "forever"`: a document stays. SD202 reports a deleted document that keeps no alias. An author can edit a document, unless its type locks text, as a decision does. A document in force ends only in the way of its type ([a document in force](types.md#a-document-in-force)):
  - a decision ends with `superseded` and a successor;
  - a requirement ends with a `REMOVE` line or `spec-dna mv`;
  - a procedure, or a document with no requirement left, ends with `retired` or `superseded`.
- `keep = "until-finished"`: a deleted document gives no SD202. In the `intent` layer, `finish` deletes the folder of a change, and the limits `max-started` and `stale-days` apply. Another layer with this value gets the SD202 exemption and the limits `max-docs` and `max-chars`. It has no `finish` command, no SD911 and no SD912.

`context` sets how `spec-dna context` serves the documents of the layer:

- `context = "always"`: the layer can fill the plan of `context` without a named target. The order of the layers by level replaces the type order of 0.5.
- `context = "on-request"`: `context` serves the documents of the layer only when a target names them, or when `show` reads them. The plan counts them in one line and lists no file.

### Default graph

`init` writes the default graph for a project of 30 documents or more. A project with no `[layers]` table also gets it, but without the last layer (`summaries`). In the profile `lite`, the roll-up is off, so `init` writes the default graph without `summaries` there too. The column "Level" is a result of the graph. It is not a key.

| Layer | Types | `moves-to` | `linked-from` | `keep` | `context` | Limits | Level |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `foundation` | `product`, `system`, `terms` (`files`) | none | none | `forever` | `always` | `max-chars = 30000` | 0 |
| `rules` | `rule` | none | none | `forever` | `always` | `max-docs = 30` | 0 |
| `requirements` | `requirements` | none | none | `forever` | `always` | none | 0 |
| `interfaces` | `interface` | none | none | `forever` | `always` | none | 0 |
| `decisions` | `decision` | none | none | `forever` | `always` | none | 0 |
| `procedures` | `procedure` | none | none | `forever` | `always` | none | 0 |
| `research` | `research` | `decisions`, `requirements` | `decisions`, `requirements` | `forever` | `on-request` | none | 1 |
| `intent` | `intent`, `spec`, `plan` | `requirements`, `interfaces`, `rules`, `decisions`, `procedures` | none | `until-finished` | `on-request` | `max-docs = 30`, `max-started = 3`, `stale-days = 14` | 1 |
| `incidents` | `incident` | `intent` | `rules`, `procedures`, `decisions`, `requirements`, `interfaces`, `intent` | `forever` | `on-request` | none | 2 |
| `pending` | `roadmap`, `questions` (`files`) | `intent`, `decisions` | `intent`, `requirements`, `decisions` | `forever` | `on-request` | `max-docs = 2` | 2 |
| `summaries` | `summary` | none | none | `forever` | `always` | none | 0 |

The layer `summaries` holds the summary of each area of the layer `requirements` ([Roll-up](types.md#summary)). Its folder is `summaries/`, and the path `summaries/<area>.md` is the summary of the folder `requirements/<area>/`. `spec-dna layer add summaries` adds it to a project that has no such layer. A project of 0.7.1 with no summary has no new diagnostic. SD303 reports a `summary` document only in a project that has a `[layers]` table and no layer with the type.

A layer at level 0 needs no `linked-from`, because no layer is more stable than it. `research` and `incidents` keep `linked-from` entries, because a decision, a rule or a procedure names its source. `pending` lists `requirements` and `decisions`, because a requirement can name an open question and a decision can name the roadmap (SD901).

For a project of fewer than 30 documents, also a new project, `init` writes the small graph. It has 7 of the 11 layers: `interfaces`, `procedures`, `research` and `summaries` are not in it. If a detected root has the type `interface`, `procedure` or `research`, `init` adds that layer ([ADR 0052](adr/0052-the-layers-that-init-adds.md)). `layer add` adds a missing layer later.

| Layer | `moves-to` | Level |
| --- | --- | --- |
| `foundation` | none | 0 |
| `rules` | none | 0 |
| `requirements` | none | 0 |
| `decisions` | none | 0 |
| `intent` | `rules`, `requirements`, `decisions` | 1 |
| `pending` | `intent` | 2 |
| `incidents` | `intent` | 2 |

Each layer of the small graph keeps its `keep`, `context` and limit keys from the default graph. Its `moves-to` and `linked-from` lists name only the layers that the small graph has, and `pending` moves only to `intent`.

## Areas and groups

An area is a folder under `requirements/`. The key `areas` lists the areas. `init` proposes them when it detects 2 or more. Two names of `areas` never differ only in case. A group is a named set of areas:

```toml
areas = ["valves", "sensors", "reports"]

[groups]
operations = ["valves", "sensors"]
reporting = ["reports"]
```

`[budgets.area]` sets the size budget of an area ([Area budget](#area-budget)). The budget reads the folders, not the key `areas`.

A project has no group by default, and `init` never proposes one. A group is a view. The options `--group <name>` of `status`, `stats` and `context` read it. A group never makes a folder, an id or a requirement key.

**Names of `areas`.** Each name has these rules:

- It is one folder name.
- A name is not listed twice.
- Two names that differ only in case (`valves` and `Valves`) are an error (exit code 3). The reason is that a file system that ignores case gives one folder for both.

The comparison changes only the letters A to Z. `new` and `mv` stop with exit code 2 for a path whose area differs from a name of `areas` only in case.

## The table `change`

```toml
[change]
policy = "three-class"                      # "three-class", "two-class" or "none"
gate = "block"                              # "block", "warn" or "off"
# layers whose documents make a change higher-risk
high-risk-layers = ["interfaces", "rules"]
high-risk-paths = []                        # globs from the repository root
# a diff with more files or more lines gets a higher-risk proposal
large-change = { files = 100, lines = 10000 }
# a change that edits a match gets a higher-risk proposal
watch-paths = ["CONTRIBUTING.md"]
shared-paths = ["docs/roadmap.md"]          # documents that each change can edit (SD913)
free-task-fields = ["State:"]               # task fields that SD943 does not compare
# documents that one change can touch before SD905
max-fanout = 8
# paths that one task of an approved plan lists before SD924 (1 to 20)
max-task-files = 3
# "none", "higher-risk" or "all": the changes that need a record
acceptance-for = "higher-risk"
# the acceptors that a higher-risk change needs (1 to 3)
higher-risk-acceptors = 1
# the most bytes of an acceptance record (16384 to 65536)
max-record-bytes = 16384
# a spec lists the rules that the change must keep true (SD936, SD937)
invariants = true
# "base" or "branch": where an approval can be (default: "base")
approval = "branch"
approvers = ["owner@example.test"]          # the author e-mails of the approval commits
# a local branch, for a repository with no remote (default: none)
base = "main"
```

The table `[change]` sets the change process: the change classes that the project uses, and the strictness of the gate. [The change guide](guides/change.md) gives the process. The key `policy` is required in the table. A project with no `[change]` table has the policy `none`, so an upgrade adds no new gate.

For a new project, `spec-dna init` writes the table with the policy `three-class` and the gate `block`. The table has the 6 keys `policy`, `gate`, `high-risk-layers`, `high-risk-paths`, `shared-paths` and `max-fanout`. `init --reconfigure` keeps their values ([init.md](init.md)). `init` also writes `approval` and `approvers`: see [Approval in the branch](#approval-in-the-branch). In a new configuration of `standard` and `strict`, it also writes `large-change` and `watch-paths` ([init.md](init.md#questions)).

In the profile `strict`, `init` also writes `higher-risk-acceptors = 2`. `init` never proposes the key `base`, but `init --reconfigure` keeps it. An unknown key is an error (exit code 3).

`policy` has these values:

| Policy | Classes | Meaning |
| --- | --- | --- |
| `three-class` | `small-fix`, `routine`, `higher-risk` | The default for a new project. |
| `two-class` | `routine`, `higher-risk` | Each change has an intent. It runs the same checks as `three-class`. |
| `none` | none | No change process: the layers and their checks only. |

With `policy = "none"`, 2 groups of codes are off:

- the group `changes` (SD905 and SD910 to SD926)
- the group `acceptance` (SD927 to SD942)

spec-dna disables them before it reads `[rules]`, so a rule of the file cannot enable them. SD921 (a requirement of a `forever` layer changed with no intent folder) is one of them. In `lite` it is off by default. Thus a project that sets a policy and runs `lite` can enable it with `[rules] changes = "warning"`.

The key `gate` sets the severity of SD910. The order of the sources for SD910 is:

1. The policy `none` disables it.
2. A rule for SD910 in the table of a root, or in `[rules]` (the group `changes` also sets it).
3. The key `gate`: `block` is an error, `warn` is a warning, `off` is off.
4. The profile ([profiles.md](profiles.md)): a warning in `lite`, an error in `standard` and `strict`.

With `gate = "block"`, a change to the artifact of a stage needs the approval of the earlier artifact. With `approval = "base"`, the base tree must show it. With `approval = "branch"`, an approval commit of an approver in the branch also counts.

The keys have these effects:

- `high-risk-layers` and `high-risk-paths` set the minimum class of a change. SD917 reads them.
- `large-change` and `watch-paths` set the proposal of the class, and SD917 reads them too ([The class floor](#the-class-floor)).
- `shared-paths` lists the documents that SD913 does not report. A path that no change owns, such as a roadmap, is not outside the plan of a change.
- `free-task-fields` lists task fields that a project writes while it works, so that SD943 does not report their edit (see below).
- `max-fanout` is the limit of SD905.
- `max-task-files` is the limit of SD924, and it is the size of a task that a person can review. `init` does not write it, and `init --reconfigure` keeps the value that the file has. An absent key means 3.

**`free-task-fields`.** A task of the `Order` section of a plan has fields: the labels `Files:`, `Verify:`, `Hours:`, `Actual:`, `Skip:` and `By:`. SD943 does not compare `Actual:` and `Skip:`. This key adds labels to that list, for a field that a project writes after the approval, such as `State:`. A label is exact and case-sensitive. It follows white space or the start of the task, and it is not in a code span. The field ends at the next label of the task, at the next label of the list, or at the end of the task. The labels `Files:`, `Verify:`, `Hours:` and `By:` are an error, because the gate reads them. The key frees only the fields that the base tree lists too, so a branch cannot free its own edit with a change of `spec-dna.toml`: merge the key before the first free edit. The key changes SD943 only. The gate does not know the labels of the key. A label right after the text of `Files:`, with no other label of a task (`Verify:`, `Hours:`, `Actual:`, `Skip:` or `By:`) between, is part of the `Files:` field for the gate, so a path in its text counts as a path of the task: SD943 does not report the edit, and SD913 does not report that file. Write such a field after another label of the task, such as `Verify:`. `init --reconfigure` keeps it.

**`shared-paths`.** `spec-dna accept` also adds each glob to `scope` of the acceptance record. Thus a code file that a glob matches is in `paths` ([accept](commands.md#accept)). Use the key for a root file that has no `/`, no `.` and no `*` in its name, such as `Makefile`. The plan cannot put such a name in `scope`. No other check reads the key. An empty glob is an error (exit code 3).

### The class floor

[`classify`](commands.md#classify) prints the proposal of the class of a change. SD917 reads the same proposal. 2 keys of `[change]` enable the rows `watch` and `size`. With no key, the row never applies. The checks read both keys from the configuration of the head, and not from the base.

The rows `watch` and `size` apply only to a change of the branch ([The change of the branch](commands.md#the-change-of-the-branch)). Another change whose `Files` match a path of the diff gets neither row. The reason of the row `size` is in [SD917](diagnostics.md#checks-of-the-change-lifecycle).

`watch-paths` is a list of globs, with the rules and the messages of `high-risk-paths`. A path of the diff that belongs to the change of the branch and that matches a glob gives the row `watch`. At the moment `plan`, an item of `Files` that matches a glob gives it too. At the moment `code`, the items of `Files` do not count, so an item that the diff does not touch gives no row. An empty list is the same as no key.

In a new configuration of `standard` and `strict`, `init` writes the detected test gates and rule files as globs, such as `**/AGENTS.md`. `upgrade` adds no key, so a project with a configuration sets it by hand. `init --reconfigure` adds no key, with one exception: a configuration with the table `[system]` gets the glob `<model>/**` at the end of the list, unless a glob already matches a nested source of the model folder (`<model>/x/y.c4`). Thus a change that edits a `.c4` source gets the proposal `higher-risk`. See [The table `system`](#the-table-system).

`large-change` is an inline table `{ files = <n>, lines = <n> }`. Both keys are necessary, and each value is an integer from 1 to 1000000. Another form is an error of the configuration (exit code 3), and the message names `change.large-change`.

The row `size` applies at the moment `code`, when the diff of the change has more files or more lines than the table. Equal to the limit is not more. With no key, the row does not apply. `init` writes the key only in a new configuration. In a new configuration of `standard` and `strict`, it writes `{ files = 100, lines = 10000 }`. `init --reconfigure` and `upgrade` add no key.

- The files are the paths of the diff that belong to the change of the branch and that count (see below). A move is 2 paths, a deletion and an addition.
- The lines are the added and the deleted lines of these paths, with the lines of both paths of a move. They come from `git diff --numstat` with no detection of renames. An untracked file adds its lines. A binary file adds 0 lines.
- The diff is the working tree against the base. With `classify --head`, it is the commit of `--head` against the base. A merged change that waits for `finish` has no path in the diff of the default branch. Thus `classify --head` reads the size of its pull request ([A merged pull request](commands.md#a-merged-pull-request)).

The rows `watch` and `size` skip the files that the tool writes, because a person does not edit them:

- A path that `init` writes whole never counts. These paths are:
  - `spec-dna.toml`
  - the skill `.claude/skills/spec-dna/SKILL.md`
  - the 5 agent files of the harness in `.claude/agents/` (`verifier.md`, `acceptor.md`, `Explore.md`, `implementer.md` and `code-simplifier.md`)
  - `.claude/agents/model-team.md`
  - the 11 files `.claude/skills/spec-dna-<skill>/SKILL.md`
  - the 12 paths of the copies in `.agents/skills/`, when the configuration of the head or of the base sets `agents-skills = true`. These are the adapter copy `.agents/skills/spec-dna/SKILL.md` and the 11 files `.agents/skills/spec-dna-<skill>/SKILL.md`
  - `.github/workflows/spec-dna.yml`
  - the starter files of the evals, when the head has `[evals]`
  - `REVIEW.md`, when the harness of the head writes it: a level other than `none`, and `review-md` on
- `AGENTS.md` and `CLAUDE.md` count only when their text differs from the text of the base. The comparison removes the generated lines from both texts. These are the adapter line and the model-team line, each line as `init` writes it for the head, with its marker. The version in the marker can be older.
- `.claude/settings.json` counts only when its JSON differs from the JSON of the base. The comparison removes the entries of spec-dna from both. A text that is not valid JSON counts, and so does a text with a key twice in an object. The entries of spec-dna are:
  - each hook handler that is exactly `{"type": "command", "command": <c>}` with a command `c` that the harness of the head writes (another command, type or field counts)
  - each hook group that holds only such handlers and has the matcher of the harness (another matcher or field counts)
  - each value of `permissions.deny` that the harness of the head sets
- `.pre-commit-config.yaml` and `.husky/pre-commit` count only when their text differs from the text of the base. The comparison removes the hook of spec-dna from both. The hook of spec-dna is each of these:
  - the local hook with `id: spec-dna` and the `entry` that `init` writes (a hook with another entry or another key counts)
  - a line `spec-dna check --staged` or `spec-dna check`
- An item of `Files` counts as its text. An item that names a file of the first point does not count. An item that names `AGENTS.md`, `CLAUDE.md`, `.claude/settings.json`, `.pre-commit-config.yaml` or `.husky/pre-commit` does not count either: for these files, only their text in the diff counts.
- Each other path counts, also a path whose name starts with `spec-dna` and that `init` does not write, such as `schema/spec-dna.schema.json`.

Thus an `upgrade` commit that changes only the generated lines gives no row `watch` or `size`. In the marker of a generated line, the version has digits and dots only, and the hash has hex digits only.

These limits stay in 0.12.0:

- If a change deletes the line `spec-dna check --staged` of a hook file, or the whole hook `spec-dna`, no row and no other code reports it.
- If `init` runs after a harness change, `CLAUDE.md`, `AGENTS.md` and `.claude/settings.json` count. The reason is that the lines and the entries are no longer the ones of the base.
- If `init` rewrites the adapter line of an older release than 0.7.0, the file counts once.

Only the rows `layer-delta`, `layer-diff` and `path` set the class for the acceptance ([the acceptance record](#the-acceptance-record)). A field `implements:` of the intent lifts SD917 for the rows `watch` and `size` ([Fields of an intent](types.md#fields-of-an-intent)).

### The acceptance record

Some changes need an acceptance record before `finish`. The record is one TOML file. In it, an agent that did not write the code says what it tried and what it found. The skeleton comes from [the command `accept`](commands.md#accept), and [the glossary](glossary.md) names the terms.

The codes SD927 to SD942 are in the rule group `acceptance`. They are off in `lite`. In `standard` and `strict`, SD942 is a warning and each other code is an error ([profiles.md](profiles.md)).

`acceptance-for` selects the changes that need a record:

- `"none"`: no change needs one by this key.
- `"higher-risk"`: a change needs one when its class for the acceptance is `higher-risk`.
- `"all"`: each change that has a plan needs one.

The default depends on the profile: `"all"` in `strict`, and `"higher-risk"` in `standard` and `lite`. `init` writes the key in no profile, so a change of `profile` also changes the default. In `lite` the codes are off, so the key has an effect only with a rule that enables the group `acceptance`. Another value than the 3 is an error of the configuration (exit code 3).

The class of a change for the acceptance is `higher-risk` when one of these is true. Else it is `routine`:

- The intent in the working tree has `class: higher-risk`, or its `class` is absent, empty or not valid.
- The intent in the tree of the base has `class: higher-risk`.
- A commit of the branch has an intent with `class: higher-risk`.
- A shallow clone cuts the branch. `check` and `finish` then give the stricter result and name `fetch-depth: 0`.
- The minimum class of SD917 is `higher-risk`. This is the case of the rows `layer-delta`, `layer-diff` and `path` of [the class floor](#the-class-floor). The rows `watch` and `size` do not count here. These 3 rows apply in these cases:
  - A path of the diff or of `Files` matches `[change] high-risk-paths`.
  - The delta or the diff names a requirement of a layer of `high-risk-layers`.

Where the diff deletes the folder of the change, the head has no intent. Then the newest intent of the change takes the place of the intent of the head in the first point. The newest intent is at the last commit of the branch that has the folder, else in the base tree. Thus an absent or invalid class there is `higher-risk` too, and `check` after `finish` reads the class that `finish` read. The history of the branch counts only an explicit `higher-risk`.

Thus a branch cannot lower or remove the class to skip the record. A change that a person merged into the base as `routine` stays `routine`.

A plan that a commit added when `spec-dna.toml` pinned a version before 0.8.0 needs no record. `next` and `finish` print one note for it, and the note names the prompt of the acceptor. To use a record for such a change, start the acceptor with the prompt of the note.

When the folder of the change has `acceptance.toml`, the change needs its record as a change of 0.8.0 does. `finish` checks the record at step 5.2. The note is only for a change whose folder has no record and that would need a record with a new plan. A change in `lite`, and a `routine` change in `standard`, get no note.

A branch can edit `spec-dna.toml`. Thus the rule reads each value of the configuration as the stricter of the head and the tree of the base:

- The acceptance is on when SD927 is on in the head or in the base.
- `acceptance-for` is the stricter of the 2 values, each with the default of its own profile (`all` before `higher-risk`, and `higher-risk` before `none`).
- `high-risk-paths` and `high-risk-layers` are the union of the 2 lists.
- `higher-risk-acceptors` is the larger value.

The head can disable a code of the group `acceptance` that the base has on. Then the record checks (SD927 to SD935 and SD938) use the severities of the base. `finish` also reads the codes SD936, SD937, SD939 and SD940 with the base. `next` and `accept` read these 4 codes and SD942 in the same way. In `check`, these 5 codes follow the head.

A base tree with no `spec-dna.toml` (a pull request that adopts spec-dna) has nothing to lower, so the head decides. A base `spec-dna.toml` that does not parse gives the strictest values: the acceptance on and `acceptance-for = "all"`. The commits between the base and the head add nothing, because they cannot lower the base. A pull request that lowers a value and merges is the act of a person, so the next change reads the new value.

`higher-risk-acceptors` is the number of `[[acceptor]]` entries that the record of a `higher-risk` change needs. The class is the class for the acceptance. A `routine` change needs 1 entry. The default is 1. It is an integer from 1 to 3, and another value is an error of the configuration (exit code 3).

`init` writes `2` in the profile `strict`, and `init --reconfigure` keeps the value that the file sets. A project that never runs `accept` meets the key only when it sets it.

**`max-record-bytes`.** The most bytes of an acceptance record in the folder of a change. It is an integer from 16,384 to 65,536, and the default is 16,384. Another value is an error of the configuration (exit code 3). `accept` refuses a record over the value, and SD928 reports one ([ADR 0054](adr/0054-a-record-for-a-large-change.md)). The brief of `accept` names the value to the acceptor ([commands.md](commands.md#accept)).

- The head configuration gives the value. It is not the stricter value of the head and the base, as the keys of the rule above are. SD503 reports a change that edits `spec-dna.toml` and other files, so set the key in a change of its own.
- Each record has at most 65,536 bytes, also an archive file. A later change of the key does not make an archive file invalid.
- A rebase of a branch over a commit that raises the key changes the configuration at the commit of its record. SD928 then reports the brief of the entry. Merge the base into the branch instead, or accept again.
- `init` does not write the key, and `init --reconfigure` keeps the value that the file sets.

**`invariants`.** The key is a boolean, and the default is `false`. With `true`, a spec declares the rules that its change must keep true in a section `Invariants`, and the record answers each one (SD938).

- With `true`, `spec-dna new spec` writes the section `Invariants` with the item `none`.
- A spec lists there the rules that the change must keep true as `<doc-id>#<key>@<hash>`. SD936 and SD937 check the items.
- `accept` writes one `[[invariant]]` entry for each item, and SD938 asks for its answer.
- `init` writes `true` in the profile `strict`, and `--reconfigure` keeps the value that the file sets.

Without the key, a section `Invariants` is plain text. SD936 and SD937 are then off in each profile, also with a rule for the group `acceptance`. Another type than a boolean is an error (exit code 3).

A project that upgrades from 0.7.1 gets no new error without this key, because `upgrade` does not write it. A spec that a commit added when `spec-dna.toml` pinned a version before 0.8.0 keeps its section `Invariants` as plain text ([the codes](diagnostics.md#invariants-and-deviations-sd936-to-sd940)).

The section `Deviations` of a plan needs no key: the record holds the deviations, so they are on where the acceptance is on.

The lifecycle checks compare the head with the merge base of a base revision and `HEAD`. The base revision is the first of these:

1. `--base`.
2. `refs/remotes/origin/HEAD`. `git remote set-head origin <branch>` sets it.
3. `refs/heads/<base>`, where `<base>` is the key `base`.

spec-dna never guesses a branch: it reads only the branch that the file names, and it uses no network. A repository with no remote has no `origin/HEAD`, so set `base` there.

If the branch does not exist and there is no `origin/HEAD`, the base is unknown. This is not an error, because a CI clone often has no local branch. If the branch exists but has no common history with `HEAD`, the note says so. The commands print a note, `check` runs only the checks of one tree, and `--base <rev>` gives the base.

`status`, `next`, `finish` and `check` read the key. `finish` reads it for each policy.

**`base`.** A name of a branch has these rules, and a bad name is exit code 3:

- It is not empty.
- It has no space and no `..`.
- It has none of `~ ^ : ? * [ \`.
- It does not start with `-` or `/`.
- It does not end with `/` or `.lock`.

The later merge base with `origin/HEAD` replaces an older `--base`. The key `base` does not start this rule ([commands.md](commands.md#check)).

A change of `base` edits `spec-dna.toml`, so SD503 applies: make it a change of its own.

### Approval in the branch

`approval` sets where SD910 looks for the approval of the earlier artifact of a change:

| Value | Meaning |
| --- | --- |
| `base` | Only the base tree holds approvals. This is the default and the rule of 0.6. |
| `branch` | An approval commit of an approver in the branch also counts, if it comes before the work that it approves. |

`approvers` lists the author e-mails of such a commit. The comparison ignores case and needs an exact match. Thus a person who hides an e-mail on the code host lists the `noreply` address too.

List persons only. The address of an agent or a bot gives the warning SD926 (`approver-agent`), because a commit of that author can come from an agent. Examples are `noreply@anthropic.com` and an address that ends with `[bot]@users.noreply.github.com`. An e-mail is not a proof of identity. [ADR 0012](adr/0012-approval-in-the-branch.md) states the limit: the code host is the control.

With `approval = "branch"`, a record that has a deviation needs the acknowledgement of an approver (SD934). The command `spec-dna approve <slug> acceptance` adds the e-mail of its author to `acknowledged-by` of the record and commits the record alone. SD932 checks each commit that adds or edits the record ([the acknowledgement](diagnostics.md#the-acknowledgement-with-branch)). With `base`, the merge of the pull request acknowledges the deviations, and spec-dna does not use SD932 or SD934. Both codes read `approval` as the stricter of the head and the base tree.

With `approval = "branch"`, the owner permits a third acceptance run with a new approval commit of `plan.md` by an approver. SD941 stops the third record until then ([the stop rule](diagnostics.md#the-stop-rule)). The rule reads `approval` as the stricter of the head and the base tree, so a branch cannot disable it with its own `spec-dna.toml`.

These values are an error (exit code 3):

- `approval = "branch"` with no `approvers`, or with an empty list.
- `approval = "branch"` with `profile = "strict"`. `strict` reads the approvals of the base only.
- An item of `approvers` that is empty, that holds `*`, or that has no `@`. A wildcard matches each author, so ADR 0012 rejects it.

`approval = "branch"` needs the full history of the branch. A shallow clone gives the result of `base`, and when the merge base is not reachable SD910 reports reason 5. Use `fetch-depth: 0` in a workflow that runs `check`.

`init` writes `approval = "branch"` for `lite` and `standard`, and `approval = "base"` for `strict`. The approvers come from these sources:

- `--approver <e-mail>` (it can repeat)
- the key `approvers` of an answers file
- the answer to the approvers prompt of question 5

If none of them gives a list, `init` uses your `git config user.email`, but never the address of an agent or a bot. There is no person to list when git has no `user.email`, or when its e-mail is the address of an agent or a bot. Then `init` writes `approval = "base"` and no `approvers`, and it prints a note.

An address of an agent or a bot in `--approver` or in the answers gives exit code 2. An upgraded project keeps `base`. A change of these keys edits `spec-dna.toml`, so SD503 applies.

## The table `owners`

`[owners]` maps a glob from the repository root to a list of role names. A change that edits a path that a glob matches needs an [acceptance record](#the-acceptance-record). In that record, an acceptor entry names each matched role in `roles`. A role has no file of its own. It is a word that the record repeats. The acceptor reads the matched paths as a reviewer of that role.

```toml
[owners]
"src/auth/**" = ["security-reviewer"]
"migrations/**" = ["db-reviewer"]
```

- A glob has the form of `change.high-risk-paths`, with the match of [Patterns and globs](#patterns-and-globs). A glob is not empty and is not absolute. A glob has no `\`, `.` or `..` segment.
- A role name is `[a-z][a-z0-9-]*` with 40 characters or fewer. A person entry (`@<login>` or an e-mail) is no role in 0.8.0, and the table keeps it out of the roles. The persons of `[owners]` come in a later version.
- A person entry gives a warning. Each command that loads the configuration prints the warning once on the standard error, and the exit code does not change: ``warning: [owners] "<glob>": "<entry>" names a person; 0.8.0 checks agent roles only, so this entry needs nothing; the persons of [owners] come in a later version``.
- Each other entry gives exit code 3, for example `Security Reviewer` or a bare `@`. A bad glob and a value that is not a list of strings also give exit code 3. The message gives the form of a role.
- Each glob that matches a role path applies. The order of the globs does not matter, so the matched roles are the union of the roles of these globs.
- The role paths of a change are the code paths of the diff that the `scope` of the change matches. They also include each code path of the diff that no `scope` of a change of the diff matches. A path that `Files` leaves out thus still needs its role (SD913 warns).
- The diff can have no code path in `scope` (a pull request with only `finish`). The role paths are then the code paths in `scope` that changed since the commit that added the plan. A glob that matches only Markdown needs no role. A path that the diff does not change needs no role.
- A matched role makes a record necessary for a `routine` change, and also with `acceptance-for = "none"`. The table is the union of the head table and the table of the base tree. A branch thus cannot drop a glob to skip a role.
- SD933 needs each matched role in the union of the `roles` of the entries. One entry with `roles = ["db-reviewer", "security-reviewer"]` answers both roles, so one pass answers each role.
- Without `--role`, the roles of `accept --brief` are the matched roles, sorted, or `acceptor` when no role matches. `--role <name>` names the roles of one entry instead, and it can come more than once.
- In `lite` the group `acceptance` is off, so the table has no effect unless a rule turns the group on. `init` writes no table.

## The table `templates`

```toml
[templates]
dir = ".spec-dna/templates"
```

`spec-dna new <type> <id> --template <name>` reads `<dir>/<name>.md` first, and then the embedded template of that name. Without `--template`, `new` uses the default template of the type: `<dir>/<default>.md` if the file exists, and the embedded template if not. A file `madr.md` in the folder replaces the embedded template of a decision. [docs/types.md](types.md#templates) lists the embedded templates.

- A project template names its `type` in its front matter. `new` stops with exit code 2 for a template with no `type`, a template of another type and an unknown template name.
- `dir` is a path relative to the repository root. An absolute path, a `..` segment, a `\` and a `:` are errors (exit code 3).
- The folder is never part of a root, also for a root `.`. `check` does not read a file there as a document, so you need no `exclude`. `check` does not read a project template for its content. The document that `new` writes gets the same checks as any other document.

## The table `evals`

```toml
[evals]
dir = "evals"
min-pass-rate = 0.8
runs = 3
max-total-usd = 20
min-free-mib = 2048
```

An eval is a task with checks that tests the agent setup of a project ([ADR 0008](adr/0008-harness-and-evals.md)). An eval is a file `<dir>/<id>.json`. The table is optional: with no table, there are no evals. The table enables `spec-dna eval run`, SD506 and SD918. `init` writes the table for a new project, unless the harness level or the answer to question 14 is `none`. For the eval file and the runner, see [evals.md](evals.md).

- `dir` is a path relative to the repository root. spec-dna drops a leading `./` and a final `/`. An absolute path, a `..` or `.` segment, a `\` and a `:` are errors (exit code 3).
- `dir` and `templates.dir` must not overlap: one folder is not the other folder, and it is not inside the other folder. If they overlap, the exit code is 3.
- The folder is never part of a root, also for a root `.`. `check` does not read a file there as a document, so you need no `exclude`. For the same reason, `REVIEW.md` and the skills that `[harness]` writes are never part of a root.
- `min-pass-rate`, `runs` and `max-total-usd` are the defaults of a run. An eval file can set `runs`. The command `eval run` can replace each of them. `pass-at` is a key of an eval file only. In `[evals]` it is an unknown key.
- `min-free-mib` is an integer of 0 or more. Another value gives exit code 3. [evals.md](evals.md#free-space) gives the check.

## The table `system`

```toml
[system]
model = "docs/system"
likec4 = "1.62.0"
# command = "tools/likec4"
export = ".spec-dna/system.json"
ignore = []
tracked = false
```

The table names the LikeC4 model of the architecture ([ADR 0063](adr/0063-the-system-model-is-a-likec4-export.md)). The table is optional: with no table, a tree behaves as before, and `spec-dna system build` stops with exit code 3. The command `spec-dna system build` validates the model with the pinned LikeC4, and writes the JSON export and its stamp. [commands.md](commands.md#system-build) gives the command.

- `model` and `export` are paths relative to the repository root. spec-dna drops a leading `./` and a final `/`. An absolute path, a `..` or `.` segment, a `\` and a `:` are errors (exit code 3).
- `likec4` is a version. By default, `system build` runs `npx --yes likec4@<version>`. The key is required, also when `command` or `SPEC_DNA_LIKEC4` runs another program: the stamp holds this version. A value that does not start with a digit, or that has another character than letters, digits, `.`, `+` and `-`, is an error (exit code 3).
- `command` is the program that runs LikeC4. It is optional, and it has no default. Use it when `npx` cannot run LikeC4, for example in a project that pins another Node version in `devEngines` (`npx` stops with `EBADDEVENGINES`), or when LikeC4 runs in a container ([the guide](guides/system-model.md#likec4-in-a-container) gives a script). The value is 1 program, not a command line: spec-dna does not split it, and it starts no shell. A value with a `/` is a path from the root of the repository, or an absolute path. A value with no `/` is a name that the search path (`PATH`) resolves. The program starts in the root of the repository, with no standard input, and it gets the arguments of `likec4`. A value that is not a string, is empty, or has a line break or a NUL byte is an error (exit code 3). A program that cannot start gives exit code 4 and a message that names the key. `init --reconfigure` keeps the key.
- The program that runs LikeC4 is the first of these: the program that the environment variable `SPEC_DNA_LIKEC4` names, the program of `command`, and `npx --yes likec4@<version>`. `system build` and `system build --check` use the same order ([commands.md](commands.md#system-build)).
- `ignore` has the form of `change.high-risk-paths`: a glob is not empty, is not absolute, has no `.` or `..` segment and is listed once.
- With the table, `check` reads the export and its stamp (SD651 and SD652), and compares the code files with the `paths` of the elements (SD653 to SD655). [diagnostics.md](diagnostics.md#the-system-model-sd651-to-sd655) gives the rules. Without `likec4`, `check` does not compare the version of the stamp. A tree with no table gives none of these codes.
- With the table, `context` names the element that owns a code path ([commands.md](commands.md#the-system-model-of-a-source-file)), and the adapter skill ends with 1 sentence that names `model` ([agents.md](agents.md#instruction-files)). `init --reconfigure` makes `[change] watch-paths` hold a glob of the model folder, in `standard` and `strict` with a policy other than `none`. `init` with no `--reconfigure`, and `upgrade`, never add this glob to `spec-dna.toml`.
- `tracked` is a boolean. Another type is an error (exit code 3). The default is `false`: git does not track the export or the stamp. Add the line `/.spec-dna/system.json*` to `.gitignore`. `system build` refuses to replace a file that git tracks, and it warns if git does not ignore them. It never edits `.gitignore`.
- With `tracked = true`, git tracks the export and the stamp. `system build` replaces them although git tracks them, and it does not warn that git does not ignore them. It warns on the standard error if git ignores one of them, because a clone then has no such file. The exit code stays 0. `check` reads the files of any clone and starts no program, so a clone with no Node has no SD651. `system build --check` proves that the elements and the relations of the export are those that LikeC4 gives ([commands.md](commands.md#system-build)). `init --reconfigure` keeps the key. The guide gives the set-up of CI ([CI with a committed export](guides/system-model.md#ci-with-a-committed-export)).
- An unknown key or a value of the wrong type is an error (exit code 3).
- `export` is not inside `.git`, and, with `tracked` absent or `false`, it is not a file that git tracks: both are errors (exit code 3). The check compares the names as written. On a file system that ignores letter case, `.GIT` and a path with other letters than the tracked file pass the check, so write the names with the case that the file system shows. The same holds for `model`: a path with other letters than the folder builds, and the hash then covers no source.
- A binary of 0.11.0 or older stops with exit code 3 on a tree that has the table `[system]`, with the message ``unknown key `system` ``. `check`, `status`, `show`, `context` and `evidence stamp` do so. Pin 0.12.0 before you add the table.

## The table `harness`

The table `[harness]` configures the harness of the Claude Code adapter of spec-dna ([agents.md](agents.md)). [ADR 0004](adr/0004-harness.md) and [ADR 0008](adr/0008-harness-and-evals.md) give the decisions. [harness.md](harness.md) gives the generated files and the hooks.

An unknown key in `[harness]` is an error, as in the rest of the file. `spec-dna init` writes the table, and `spec-dna check` compares the generated files with it (SD501, SD502, SD504 and SD505).

**`harness.skills`.** Each value is one of these 11 names: `brainstorm`, `specify`, `clarify`, `write-plan`, `execute`, `tdd`, `review`, `verify`, `finish`, `debug` and `post-mortem`. Each name is listed once.

- The name `accept` is no skill, because the acceptance is part of `review`: the key gives exit code 3 for it.
- The skill `review` brings the agent `acceptor` where the acceptance is on.
- The order of the list does not matter: spec-dna uses the order of the 11 names above.
- Each skill is the file `.claude/skills/spec-dna-<skill>/SKILL.md`.
- The names `intent`, `spec` and `plan` of 0.6 give exit code 3, and `spec-dna upgrade` renames them.

**`harness.agents-skills`.**

- `true`: `init` and `upgrade` write `.agents/skills/spec-dna/SKILL.md` and a copy of each skill of `skills` in `.agents/skills/`, with the bytes of `.claude/skills/`.
- `false`: they remove each copy that has no hand edit.
- With no key, they write no file in `.agents/`, and `check` does not read the folder.
- The key also works at the level `none`, where the skills go into `.agents/skills/` only.
- The key decides, not the profile.

**`harness.subagent-card`.**

- `init` writes the key in a new configuration only.
- It writes `true` for `standard` and `strict`.
- It writes `false` for `lite` and for a project that has [agent files of its own](harness.md#agent-files-of-the-project).
- `init --reconfigure` and `spec-dna upgrade` keep the key of the file, and add none.
- `harness.card-agents` limits the agents, and `harness.return-states` sets the state lines.

**`harness.card-agents`.** An entry is one of these:

- `*`: each agent. It stands alone.
- `spec-dna`: each agent whose file the configuration writes, and `general-purpose`.
- An agent name of 1 to 64 characters of `A` to `Z`, `a` to `z`, `0` to `9`, `_` and `-`.

The list has 1 to 32 entries. `[]` is exit code 3: to disable the card, set `subagent-card = false`. `init` writes `["spec-dna"]` in a new configuration. `init --reconfigure` keeps the key of the file, and adds none.

`spec-dna upgrade` adds `["spec-dna"]` to a file when each of these is true:

- The file sets `subagent-card = true`.
- The file has no such key.
- The project has [agent files of its own](harness.md#agent-files-of-the-project).

**`harness.return-states`.** The 4 lines replace the lines `State: ...` in these 4 places:

- step 3 of the skill `execute`
- line 6 of the card
- the hook `return-state`
- the hook `fix-limit`

`[]` disables the states in these 4 places. The lines have these rules, and another value is exit code 3:

- A line has 1 to 40 bytes of `A` to `Z`, `a` to `z`, `0` to `9`, a space, `_`, `-`, `:` and `.`.
- A line has no space at its 2 ends.
- The 4 lines are different.
- The 4 lines have 80 bytes or fewer together.

For a project that has [agent files of its own](harness.md#agent-files-of-the-project), `init` writes `[]` in a new configuration. For such a project, `spec-dna upgrade` adds `[]` to a file that has no such key. `init --reconfigure` keeps the key of the file, and adds none.

**`harness.fix-limit`.** `init` writes the key in a new configuration only: `3` for `standard` and `strict`, and `0` for `lite`. `init --reconfigure` and `spec-dna upgrade` keep the key of the file, and add none.

### Parts

These keys select the parts of the harness that `init` writes besides the agents. `check` compares each generated file with them (SD501, SD502 and SD504). A value that is not in the lists of the table is an error (exit code 3). `init` writes the 3 keys. A file that has none of them gets no skill, no `REVIEW.md` and no hook entry.

| Key | Values | Meaning |
| --- | --- | --- |
| `skills` | a list of the 11 names | The skills of the workflow pack ([harness.md](harness.md#the-workflow-pack-and-reviewmd)). Each one is the file `.claude/skills/spec-dna-<name>/SKILL.md`. `[]` writes none. The item `skills` below the table gives the default and the old names. |
| `review-md` | `true` or `false` | `true` writes `REVIEW.md` in the repository root. |
| `protect-tests` | `"fix-branches"`, `"always"` or `"off"` | It selects when the hook `protect-tests` asks before an edit of a tracked test file. `"fix-branches"` asks only on a branch that starts with `fix/`. `"always"` removes the branch test. `"off"` writes no hook. An empty `[evidence] tests` list also writes no hook. |

`init --reconfigure` keeps a part that the file sets. A part with no key gets the default of a new project.

**`skills`.**

- When `[change] policy` is not `none`, `init` proposes skills (`spec-dna skill list`; [ADR 0023](adr/0023-default-skills-from-the-release-table.md)). At the level `lean`, it proposes the skills that are on by default. It proposes all 11 at the level `full`, and 3 at most for the profile `lite` at the level `lean`.
- When the policy is `none`, `init` proposes `[]`.
- `upgrade` renames an old name to the new names that are on by default.
- An old name `intent`, `spec` or `plan` is an error (exit code 3): the message names the new names and `spec-dna upgrade`.

### Roles

`[harness.roles.<role>]` has these keys. The roles are `orchestrator`, `verifier`, `acceptor`, `researcher`, `implementer`, `code-simplifier` and `helper`. The entry `advisor` of 0.10.4 still parses ([The entry `advisor`](#the-entry-advisor)). The keys `reviewer` and `spec-writer` of spec-dna 0.5 give exit code 3. The role `reviewer` is now `verifier`. The role `spec-writer` ended.

| Key | Roles | Meaning |
| --- | --- | --- |
| `claude-code` | all | The model for Claude Code: an alias (`opus`, `sonnet`, `haiku`, `fable`), a model id, `inherit` or `none`. `none` disables the role. `inherit` gives the agent file `model: inherit`; for the orchestrator and the helper it writes no key. A later adapter adds its own key, for example `codex`. |
| `effort` | all but `helper` | `low`, `medium`, `high`, `xhigh`, `max` or `inherit` (no effort is written). |
| `fallback` | `orchestrator` | The models of `fallbackModel` in `.claude/settings.json`, in order. Default `["opus", "sonnet"]`. `[]` writes no `fallbackModel`. |
| `advisor` | `acceptor` | Ended in 0.11.0. The key parses, and it sets nothing ([The entry `advisor`](#the-entry-advisor)). |

The defaults:

| Role | Model | Effort | Levels |
| --- | --- | --- | --- |
| `orchestrator` | `opus` | `xhigh` | `lean`, `full` |
| `verifier` | `opus` | `high` | `lean`, `full` |
| `acceptor` | `opus` | `high` | `lean`, `full`, only with the skill `review`, and never in the profile `lite` |
| `researcher` | `haiku` | `high` | `lean`, `full` |
| `implementer` | `sonnet` | `high` | `full` |
| `code-simplifier` | `sonnet` | `high` | `full` |
| `helper` | `haiku` | none | `lean`, `full` |

The table gives the defaults of the binary: a role that the file does not set takes them.

A role that the level does not include is an error, for example `harness.roles.implementer`: the role is in the level `full`. The role `acceptor` is in each level, but a configuration has it only with the skill `review`, and the profile `lite` has it never. A configuration that has no such role (no skill `review`, or the profile `lite`) writes no agent file. It keeps the entry of `acceptor` only when `claude-code` or `effort` is not the default, and a new project writes no entry for it. These rules apply to the values:

- A model is a string that is not empty and has no spaces.
- The orchestrator cannot be `none`, and its effort cannot be `max`.
- A value in `[harness.efforts]` cannot be `max`.
- For `modelSettings`, spec-dna maps an alias to a model id. A value with a context suffix, such as `opus[1m]`, and the values `opusplan`, `default` and `best` have no id. For such a main model, spec-dna writes no effort, and `init` reports it.

### The entry `advisor`

The role `advisor` ended in 0.11.0 ([ADR 0062](adr/0062-the-advisor-role-leaves-the-product.md)), because Claude Code turns the advisor feature off on 2027-01-05 ([changelog](https://claude.com/changelog/claude-code-advisor-turns-off-by-default)). The rules of 0.10.4 for the entry are gone. A file of 0.10.4 still parses, and a table with no row still means `fable` for `upgrade`, which removes `advisorModel`, and for `transcript --cost`, which prices past advisor calls:

- `[harness.roles] advisor = { ... }` has the keys `claude-code`, `agent` and `effort`. The `claude-code` and `agent` values must be a string that is not empty and has no space, and no other rule applies to the model. An unknown key, a value that is not a string, or an effort that is not valid, still gives exit code 3.
- The key `advisor` of the entry `acceptor` must be `true` or `false`, and it sets nothing.
- `init` and `upgrade` write nothing for these keys. `init --reconfigure` writes the new `[harness.roles]` with no entry `advisor` and no key `advisor` in the entry `acceptor`.
- SD508 `advisor-configured` is a warning in `standard` and `strict`, and it is off in `lite` and at the level `none`, which writes no harness file ([diagnostics.md](diagnostics.md#adapters-harness-configuration-and-evals-sd501-to-sd508)). It fires when the entry names a model: the `claude-code` value is not `none` and not `inherit`, or the entry has no `claude-code` (0.10.4 read that as `fable`). A table with no entry, and an entry with `claude-code = "none"` (the value that `init` wrote by default), give no SD508. The key `advisor` of the entry `acceptor` gives none.
- `upgrade` leaves the entry in the file, and the warning asks the owner to remove it after `upgrade`. Run `upgrade` first: the value of `advisorModel` that `upgrade` removes comes from the entry. If you remove the entry first, `upgrade` removes only the value `fable`, and it prints a `kept` line for another value ([harness.md](harness.md#generated-files)).

## The table `spec-dna-sha256`

[ADR 0003](adr/0003-distribution.md) (amendment "phase 2") gives the form of this table. Each release has the file `spec-dna-pin.toml`. It has the key `spec-dna` and the full table of that release. Save the file outside the repository, and run `spec-dna upgrade --pin-file ../spec-dna-pin.toml`. The command moves the pin and writes the table into `spec-dna.toml`. You can remove the lines of the targets that your project does not use.

```toml
spec-dna = "0.12.0"

[spec-dna-sha256]
"spec-dna-0.12.0-aarch64-apple-darwin" = "<64 lowercase hexadecimal characters>"
"spec-dna-0.12.0-aarch64-pc-windows-gnullvm.exe" = "<...>"
"spec-dna-0.12.0-aarch64-unknown-linux-gnu" = "<...>"
"spec-dna-0.12.0-x86_64-apple-darwin" = "<...>"
"spec-dna-0.12.0-x86_64-pc-windows-gnu.exe" = "<...>"
"spec-dna-0.12.0-x86_64-unknown-linux-gnu" = "<...>"
"spec-dna-0.12.0-x86_64-unknown-linux-musl" = "<...>"
```

- If the pin is the version of the binary, each command validates the table. Each key must be a release asset of that version: one of the 7 targets, with `.exe` for the 2 Windows targets. Each value must be 64 lowercase hexadecimal characters. A table error is a configuration error (exit code 3).
- If the pin is a different version, the binary does not validate the table. It reads only the sum of its own asset, for the message of the version mismatch. The asset names contain the version, so a table of an earlier version never matches the pin.
- The binary does not compute the sum of its own file. The install step verifies the sum. The install step is one of the install commands of the release, or the CI job that `init` writes ([docs/quickstart.md](quickstart.md)).
- `init --reconfigure` keeps the table and writes it again in the same form.
- The message of a version mismatch can give the URL and the sum of the pinned asset for this binary. It gives them if the file has that sum and has no `install-source`. Otherwise, it gives the `cargo install` command. If the table exists, the instruction to move the project to the new version names `spec-dna-pin.toml` of that release and the command `spec-dna upgrade --pin-file ../spec-dna-pin.toml`.

## The pin comes first

`spec-dna.toml` can fail to parse while its key `spec-dna` is a different version from the binary. Then the binary gives the message of the version mismatch (exit code 3), not the parse error. A file of a later version can have keys that this binary does not know. The binary finds the key `spec-dna` with a line scan of the lines before the first table header. A binary of a version before 0.4.0 does not have this rule. It reports ``unknown key `spec-dna-sha256` `` for a pin with sums.

## Budgets

The default budgets are (soft and hard, in characters):

- `product`, `system`, `roadmap` and `questions`: 8,000 and 16,000
- `terms`, `requirements`, `interface` and `spec`: 10,000 and 20,000
- `procedure`: 14,000 and 28,000
- `decision`: 7,000 and 14,000
- `rule` and `summary`: 3,000 and 6,000
- `incident` and `intent`: 6,000 and 12,000
- `research` and `plan`: none. A plan of small tasks grows with the size of the change, and `finish` deletes it. `[budgets.plan]` sets a budget.

A budget counts the Unicode characters of the body, without front matter and code blocks. The text of amendment sections counts. The one exception is the comparison with the base under `budgets.amendment-growth` ([The comparison with the base](#the-comparison-with-the-base)).

`soft = 0` disables SD701 and SD703 for a type. `hard = 0` disables SD702 and SD704, and it needs `soft = 0`, because a `hard` below `soft` is a configuration error (exit code 3). So `soft = 0` and `hard = 0` give a type no budget.

`[budgets.plan]` with 2 values above 0 gives a plan the rules of SD701 to SD704. A `[budgets.plan]` table with one key only takes the other key from the default of 0.6.1 (6,000 for `soft`, 12,000 for `hard`). An explicit `soft` above 12,000 gives `hard` the same value. An explicit `hard` below 6,000 gives `soft` the same value. Thus the table is never a configuration error.

A project that has an explicit `[budgets.plan]` keeps it. Delete the table to take the new default.

A document over the soft budget gives a warning (SD701). If it also grew against the base, it gives SD703. The hard budget compares the document with the base ([ADR 0001](adr/0001-information-model.md), "Amendments"). These rules apply:

- A new document over the hard budget is an error (SD702). The exception: a split moved it out of a document that was over the hard budget in the base (its section aliases name that document). Then it gives SD704.
- A document that was under the hard budget in the base and is over it now is an error (SD702).
- A document that was over the hard budget in the base and grew by more than `budgets.growth` characters (default 4,000) is an error (SD702). Growth up to that allowance gives the warning SD703. The comparison uses the body characters of the 2 versions.
- A document that was over the hard budget in the base and did not grow gives a warning (SD704).

A stub that `mv --stub` leaves and an index that `spec-dna index` generates have no budget. In a root with `enforce-budgets = false`, each of the 4 cases above gives SD704. `check --all` uses the same base, so a document that did not change does not give SD702. The profile sets the severity of each budget code ([docs/profiles.md](profiles.md)).

### The comparison with the base

The documents over the hard budget in the base are the debt. There is no debt file. With `growth = 0`, a document in debt cannot grow. Each budget comparison with the base ([ADR 0047](adr/0047-budget-debt-and-the-split-of-a-document.md)) follows these rules, also the comparison of an area:

- Before it compares, `check` writes the renames of the diff into the links of the base text, as `mv` writes them. The size of the base is the larger one of its sizes before and after. Thus a `mv` of another document makes no budget finding new. A link that a person writes in another way than `mv` counts.
- The renames come from the 2 trees: a moved document, section or requirement, a file with the same bytes at exactly 1 new path, a folder whose files all moved to 1 new folder, and the relative links of a moved document.
- After a [type change that SD205 accepts](diagnostics.md#a-type-change-that-sd205-accepts), the headings that the change adds do not count.
- With `budgets.amendment-growth`, the growth of the amendment sections of an accepted decision does not count, up to the value of the key. The growth over the key counts. So does the growth of the other text. The key applies to the budget of a document, not to an area. A decision that was under the hard budget in the base, and that only this growth puts over it, gives an SD704 that is not new.

SD704 of a document in debt that did not grow is not new, also in the profile `strict`. The entry `SD704 = "error"` in `[rules]`, of the root or at the top level, changes this. Then an edit of the body text of a document in debt gives a new SD704 error, until the document fits. The entry `budgets = "error"` of the group and the profile do not do this. Split such a document with [`mv <doc> --split`](commands.md#mv).

### Area budget

`[budgets.area]` sets a size budget for each area, with the keys `soft` and `hard`, in characters. With no table, no area has a budget, and `check` gives no SD705, SD706 or SD707. A field of 0, or an absent field, means no budget of that kind. A `hard` below `soft` is a configuration error (exit code 3), unless `hard` is 0.

`init` writes the table for a new project of `standard` (60,000 and 120,000) and of `strict` (40,000 and 80,000). It writes none for `lite`. `upgrade` writes none.

An area is a folder of any depth under the folder of the layer `requirements`. That folder is the root area. A document of the layer that is not under the folder is in the root area.

The size of an area is the sum of the body characters of its documents that are not inactive. A stub and a generated index do not count. For each sub-area that has a summary, the sum counts that summary in place of the documents of the sub-area. Only the highest summary of a branch counts. The summary of an area is not part of the size of that area. Thus a summary condenses a sub-area for each level above it.

The rules against the base follow the rules of the hard budget of a document:

- An area over the soft budget gives SD705. An area over the hard budget gives SD706 or SD707, not SD705.
- An area over the hard budget gives SD706 in one of these cases:
  - The area is new.
  - The area was under the hard budget in the base.
  - The area grew by more than `budgets.growth` characters.
- An area that was over the hard budget in the base, and did not grow by more than `budgets.growth` characters, gives SD707. The finding is new if the area grew. It is not new if the area did not grow.
- The base counts an area by its folders. A folder that moves is a new area.
- The finding is on the summary of the area, or on the folder of the area if it has no summary. Its `target` is the area (`.` for the root area).

To fix an area, split it into sub-areas with `spec-dna mv`, and give each one a summary with `spec-dna new summary`. The profile sets the severity ([profiles.md](profiles.md)).

## Sections of a decision

An accepted decision has 3 kinds of section:

| Kind | Key | After acceptance | `context` | `mv`, `history` |
| --- | --- | --- | --- | --- |
| Locked text | (all other sections) | Cannot change (SD405). Supersede the decision to change its outcome. | The title and the outcome are the summary. | Stays in place. |
| Amendment section | `amendment-sections` (default `Amendments`) | Can change and grow. New text that states a requirement, a BCP 14 keyword or a status word gives SD605. | Served with the outcome. | Moves into a `research` document. |
| Live section | `live-sections` (default `Status`) | Can change in place, with no SD605. Use it for a current state, such as a status or a progress section. | Served as a section of the document. | Stays in place. |

A history section (`history-sections`) is not locked text either, and `history` moves it. If you change the name in a heading, the kind of its section can change. A renamed live heading is locked text again.

## Evidence

A requirement has evidence if a test or a verification record links to it. `check` resolves 3 links:

- `verified-by` in the front matter: paths that cover every requirement of the document
- an inline marker at the end of a requirement: `- **renew**: The library SHALL ... <!-- verified-by: tests/renew.py -->`
- a `covers: <doc-id>#<key>` tag in a test file (`evidence.tests`)

The tag is plain text, so it works in a comment of any language. Examples: `// covers: loans#renew` and `# covers: loans#renew, loans#fines`. The ids follow the tag, separated by commas or spaces. The first word that is not an id ends the tag.

A `verified-by` path that is not in the git tree gives SD103. A tag that names no requirement gives SD105. An active requirement (of a `requirements`, `interface` or `rule` document with the status `active`) without evidence gives SD608. The profile sets the severities.

`show` lists the evidence of each requirement. A moved requirement keeps its tags, because its old id is an alias. spec-dna does not run the tests. A tag `covers: partial <doc-id>#<key>` records that a test proves a part of a requirement. It is not evidence ([A partial tag](#a-partial-tag)).

### A partial tag

The word `partial` comes first after `covers:`. It can be in any ASCII case, with or without one colon after it. It applies to each id of the tag: `# covers: partial loans#renew, loans#fines`. The word `partial` after an id is not this form: it ends the tag, as any other word, and the tag stays full.

- Alone, a partial tag does not clear SD608 or SD916, and it does not clear the stage `test` of `next` and `status`. The messages name it.
- A full tag or a `verified-by` of the same requirement is evidence, also next to a partial tag.
- A partial tag that names no requirement gives SD105, as a full tag does.
- `show` lists the partial tags apart from the sources, and `status` gives the token `partial <n>`. `stats --sdlc` gives the share of requirements that have a partial tag and no full evidence.
- A binary before 0.7.0 reads no id after the word `partial`, so it reads no evidence from such a tag.

### Test reports

With `[evidence] reports`, a tag proves a requirement only when a test case that binds to it passed in a fresh report. [Test reports](test-report.md) gives the bind rule, the code tree and the stamp, the report formats and the setup of a hook.

### The table `[[evidence.scope]]`

Without a scope, the stamp of a report holds the hash of the whole code tree, so an edit of any code file makes each report stale (SD614). A table `[[evidence.scope]]` gives the reports of some globs the paths that they depend on. It is optional, and each table has 2 keys:

```toml
[evidence]
reports = ["out/*.xml"]

[[evidence.scope]]
reports = ["out/engine.xml"]
paths = ["src/engine/**", "tests/engine/**"]
```

- `reports`: globs of report paths, as `[evidence] reports`. Each report that a glob matches has this scope. A report that no table matches has no scope: its stamp is the stamp of 0.10.4, byte for byte.
- `paths`: globs of repository paths that those reports depend on. A glob matches as the other globs of `[evidence]` do: `**` matches any number of folders, `*` any run of characters in one name, `?` one character. A plain name matches that path only, so write `src/engine/**` for a folder. A glob is not absolute, has no `..` segment and has no control character.
- Each key needs at least 1 glob. A missing or empty key, a value of another type, a bad glob (also an empty `paths` glob, `""` or `"/"`) and an unknown key are an error (exit code 3). An empty glob in `reports` is no error: it matches no report. A glob of spaces only is no error: it keeps its spaces and matches nothing. In `paths`, it gets the warning below. In `reports`, it matches no report, so it gives no warning, and a report that no other table matches keeps the whole tree. The message names the table by its position, for example `evidence.scope[2].paths`.
- A report that more than 1 table matches has the union of their `paths`.
- A table has no effect while `[evidence] reports` is empty, or when no report matches it.

The stamp of a scoped report holds the hash of the scope paths and the id of the scope. It covers each path of the code tree that a `paths` glob matches, with its mode and its content, and the globs themselves. So:

| Change | The report |
| --- | --- |
| An edit of a file in the scope | stale |
| An edit of a file outside the scope | fresh |
| A file that the scope matches is added (after `git add`), removed or renamed | stale |
| A file moves into the scope, or out of it | stale |
| A change of the `paths` globs (a wider or a narrower scope), also when no file changes | stale |
| A stamp of the whole tree, and a scope now (or the reverse) | stale |

The scope reads the code tree as the whole-tree hash does: the files that git tracks, except the paths that `tree-exclude` matches (by default each Markdown file), the folders of the `intent` layer, `.spec-dna/`, the tool files and the reports. Thus a glob that only a Markdown file matches matches nothing, and a new file counts only after `git add`. A move with a plain `mv` shows as a removed path and a new path that git does not track, so it makes the report stale only when the old path was in the scope. Use `git mv`, or `git add`, before the stamp.

`evidence stamp` and `evidence run` print the scope of each report ([evidence](commands.md#evidence)). For each scope glob that matches no path (also next to a glob that matches), they print a warning, and that glob adds nothing to the stamp until a path begins to match. A glob that starts with `./` never matches, because the matcher reads `.` as a folder name. Braces are plain characters, so `{a,b}` does not mean "a or b": `src/{a,b}/**` matches a folder with that exact name, and `tpl/{{name}}/**` matches the folder `tpl/{{name}}`. They also warn for a case whose `file` is a path of the code tree that the scope does not match.

Limits:

- spec-dna does not check that the scope holds the test files of the report. If it leaves out the test file of a case, an edit of that test leaves the report fresh, and a tag that binds to the case still proves its requirement. Put the folders of the tests in `paths`.
- A scope is the choice of the project. A scope that is too narrow lets a report stay fresh after a change that matters.
- A tree that has the table in `spec-dna.toml` does not run with 0.10.4: the commands that read the configuration (for example `check`, `status`, `show`, `context`, `skill list` and `evidence stamp`) stop with exit code 3 and `unknown key evidence.scope`. The `hook` commands read no configuration, so `hook subagent-card` and `hook pre-commit` exit with 0. A stamp of a scoped report has the line `scope`, and 0.10.4 reads it as an unreadable stamp (SD615) when the table is not in the file. So one tree must run one binary. A stamp of 0.10.4 for a report that has a scope now is stale: run the tests and `evidence stamp` again.
- `evidence run` still needs the whole tree to stay the same during the run, as for a report with no scope.
- The warning for a case reads the `file` of the case as a path of the code tree, with a leading `./` cut. An absolute path, a path with `..` and a case with no `file` give no warning.
- A symbolic link in a scope counts by the path that it names, not by the content of its target. An edit of the target outside the scope leaves the report fresh, and a new link text makes it stale.
- A file that git marks `assume-unchanged` or `skip-worktree` can change with no SD614, as in 0.10.4.
- With `--base`, swapping 2 tables of `[[evidence.scope]]` makes a finding of SD626 new, also when no report gets another scope.
- With `--base`, a change of `[[evidence.scope]]` counts as a change of `[evidence] reports`: a finding of SD626 that the change makes is new, also when the diff touches no test file.

### Proof levels and the proof debt

Each requirement of an active document has one proof state: `reliable`, `passed-once`, `verified`, `tagged`, `owed` or `none`. A marker `<!-- proof-owed: <reason> -->` records a proof debt. [Proof levels and the proof debt](test-report.md#proof-levels-and-the-proof-debt) gives the states, the level `reliable` and the reasons of a debt. The rows of `reliable-runs`, `reliable-for` and `reports` stay in the table [Keys](#keys).

## Patterns and globs

- A pattern (`legacy-ids`, `legacy-keys`) is literal text with exactly one `{n}`, which matches one or more digits, and any number of `*`. The alias does not keep the zeros at the start of the number. For example, `ADR-012-cache` gives `ADR-12`. A reference to `ADR-012` or `ADR-12` resolves to it.
- A glob (`exclude`, `applies-to`) matches a full `/`-separated path. `**` matches across directories. `*` and `?` match only inside one segment. In `applies-to`, a value without `*` or `?` is a namespace or directory, and it matches everything under it.

## Links by URL

A link with a scheme (`https:`) or a `//` prefix is external, unless it starts with one of the `self-urls`. In that case, the rest of the URL is a path from the repository root: `https://example.org/acme/specs/blob/main/docs/a.md#b` is `docs/a.md#b`. A link to a directory, by URL or by relative path, refers to the `README.md` or `index.md` document in that directory, if there is one. If a self URL names no path in the tree, spec-dna does not report it, because the URL can point to another branch or commit.

## Documents

A document is a `.md` or `.markdown` file under a root and outside every exclude. It can be a tracked or an untracked file, but not an ignored file. `check --base <rev>` reads tracked files only, as CI does. An untracked document is not part of that gate until you run `git add`. Its id is its path under the root, without the extension.

No root reads a file that `init` or `upgrade` writes whole, whatever the keys of the configuration. These files are:

- the adapter skill `.claude/skills/spec-dna/SKILL.md`
- the files of the workflow skills
- the 12 copies in `.agents/skills/`
- the generated agent files in `.claude/agents/`
- the team page `model-team.md`

The paths of 0.5 and 0.6 for these files also count. A `REVIEW.md` that `[harness]` writes stays out of each root, as in 0.8.2. A link to such a file still resolves. In a root `.`, an agent file of the project at another path stays a document.

`AGENTS.md`, `CLAUDE.md` and `REVIEW.md` in the top folder are documents in 2 cases only:

- The front matter of the file has the key `type`.
- A pointer of `[conventions]` names the file, for example `rule = ["AGENTS.md#rules"]` ([Conventions](#conventions)). Then the file is the one source of the conventions of its type.

Else `check` does not put the file in the corpus, and it gives no finding. `init` writes `AGENTS.md` and `CLAUDE.md` with no front matter, so the commit of `init` passes its own `check` in a root `.`. A project that used an untyped file of these 3 as a document must add `type` to its front matter. This applies to a document through `default-type` or a root of one type.

`check`, `status`, `finish` and the proofs of `upgrade` and `import` build the corpus in the same way. A command that sees only a path keeps the view of 0.8.2 for these 3 files.

A `README.md` or `index.md` file takes the id of its directory. If that file is directly in a root, it takes the name of the root directory.

In a root of type `research`, an id starts with a namespace. The namespace is the shortest suffix of the root path (whole segments) that no other research root has, such as `history/rollout` for `docs/history/rollout.md`. Thus the ids of 2 research roots never collide. The id without the namespace (the id of 0.2) stays a fallback name. It resolves if no other id has it and if it names one document.

A section that `mv` moved keeps its old id as an alias: the destination lists `<old-id>#<anchor>` in its `aliases`. A stub (front matter `moved-to: <id>`) has no id of its own. A generated index has the front matter field `generated: spec-dna index h:<hash>`. [ADR 0001](adr/0001-information-model.md), section "Metadata", describes the front matter.

Next: [Diagnostics](diagnostics.md).
