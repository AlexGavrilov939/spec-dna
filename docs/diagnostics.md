# Diagnostics

This page lets you look up a code that `check` reports, with its name, its severity and its meaning. A line of `check` output reads `<path>:<line>: <severity> <code> <name>: <message>`.

## Read the output

```text
docs/requirements/valves/closing.md:3: error SD103 evidence-missing: `verified-by` path `tests/valves.rs` is not in the git tree
SD103 fix: Fix the `verified-by` path. The path must exist in the git tree.
```

Every diagnostic has a stable code. A code keeps its meaning. spec-dna does not use a retired code again. An error fails `check` when the error is new against the base. A warning never fails `check`.

The text output has this order: the errors, the drift warnings, the other warnings, and one count line for each prose lint code. Then it gives the fix of each listed code once (`SD102 fix: ...`). Thus an agent needs no lookup. With `--all`, the output also has one info line for each dead link in locked text, after the diagnostics ([locked references](#locked-references)). An info line is not a diagnostic.

`check --json` prints `code`, `name`, `severity`, `new`, `doc`, `path`, `line`, `target`, `message` and `fix` for each diagnostic. It also prints `locked_links` (see [locked references](#locked-references)) and `documents`. For each document, `documents` gives the id, path, type, status, body characters and number of recognized requirements.

The tables below give the severity of each code in the `standard` profile. The profile and the rules of the root can change the severity or disable the code ([profiles.md](profiles.md)).

## The gate

The gate compares each diagnostic with the base by its fingerprint (code, document id, target). For a moved document, the comparison uses its old id, which the document keeps as an alias.

The gate reads the base with the configuration of the head, with one case. In this case, `spec-dna.toml` differs from its text in the base, and the value of `spec-dna` is the same in both. This value is the pin, read as TOML reads it, so a quoted key is the same key. The gate then diagnoses the base with the configuration of the base. It also loads the base documents with the layers of the base.

A finding that only the head configuration causes is then new. Thus a change that adds a root, or that turns `[evidence] reports` on, makes the findings of its documents or reports new. This holds for `check --base`, for `check --staged` (the hook) and for `check` with no option.

SD501, SD502, SD504 to SD508 and SD926 are the checks of the adapters, the harness, the approvers, the evals and the skills. They take the on or off state and the severity of their base findings from that configuration too. When the pins differ, the head configuration reads the base. Thus a finding that an upgrade makes is not new ([ADR 0009](adr/0009-upgrade-from-0-5.md)).

When the gate reads the base with the configuration of the base, one more rule applies. A head error is new if the base has its fingerprint only as a warning. Thus a change of `[rules]` or `profile` that raises a warning to an error does not pass the hook while `check --all` fails. This rule holds for SD624 and for a state code (SD616, SD618, SD621) too. A state code is never new, except for an error that such a change raised. With no change of `spec-dna.toml`, or with a changed pin, a severity does not make a finding new.

When the configuration of the base does not parse, the head configuration reads the base, as in 0.8.1. `check` then prints a note that says so. Thus a commit that repairs a `spec-dna.toml` that does not parse passes the gate for the documents. The checks of the harness, the approvers, the evals and the skills read the configuration of the base. Thus they have no base then, as in 0.8.1, and each of their findings is new. The adapters read no configuration of the base: they compare with the base as before.

These checks keep the configuration of the head ([ADR 0001](adr/0001-information-model.md), the amendment of 2026-11-30):

- the budgets, except the type of a base document ([Budgets](#budgets-sd701-to-sd704))
- the transitions, except the documents in force of SD205 (below)
- the checks of the change and of its state (SD911, SD912)
- the checks of drift and of truth (SD606, SD607, SD921), which are always new

SD205 also reads the base with the configuration of the base, when `spec-dna.toml` differs and the pin is the same ([ADR 0001](adr/0001-information-model.md), the amendment of 2026-12-11). It then takes the documents in force from this reading, and compares them with the head and its configuration. Thus a document in force in the base that the new configuration takes out of force gives SD205. A status that the diff writes stays a way. A document that only the new configuration puts in force gives no SD205 in that diff. With a changed pin, or a base configuration that does not parse, the head configuration reads the base.

SD613, SD614, SD615, SD617, SD622 and SD623 are always new, because the base has no report.

SD651 to SD655 are always new, as SD614 is: the export of the system model is not in the base, so no base comparison is possible ([The system model](#the-system-model-sd651-to-sd655)).

SD626 is new only where the diff touches its test file, or where a change of `spec-dna.toml` raises SD626 to an error, turns the reports on, or changes `[evidence] reports`, `[evidence] tests` or `[[evidence.scope]]`. A change of `tree-exclude` alone does not make it new. [Test reports](#test-reports-sd613-to-sd617-and-sd621-to-sd624) gives the rule.

SD624 is new in the same way. But in the diff mode, it is new only in these cases:

- The change adds or changes the requirement itself, against the base.
- The requirement becomes eligible: its document turns active, or it loses its `verified-by`.
- The diff touches the test file of the tag, the file of a failed case or the file that holds the tag.
- A change of `spec-dna.toml` raises SD624, turns the reports on, or changes the report or test files that it reads.

An edit of the document that leaves the text of the requirement as it is does not touch the requirement. The file of each failed case that the tag binds touches the finding, also the file of a case of a second name (a subclass). The report can give no `file` for such a case. Then the files that hold a subclass or an import of the test touch the finding. Where no such file is known, any change touches it. The file of a failed case of the same name that the tag does not bind does not touch the finding.

SD625 is no state code, and the base has no report: it is new where the base has no SD625 for the document, also under the old id of a moved document ([a tag in a draft document](#a-tag-in-a-draft-document-sd625)).

SD616, SD618 and SD621 are state codes and never new. The exception is SD621 for a requirement that a change adds or changes: it is new where SD617 is.

The codes SD401 to SD405, SD202, SD205, SD605, SD606, SD607, SD702, SD703 and SD921 compare the base tree with the head tree. Thus these diagnostics are always new. SD704 is not one of them: [Budgets](#budgets-sd701-to-sd704) says when it is new.

SD705 to SD707 compare the size of an area with the base by the folders of the area. SD706 is always new. SD707 is new only if the area grew. SD705 is new if the area was not over the soft budget in the base.

Without `--base`, the change codes that need a base use the merge base of `origin/HEAD` with `HEAD` ([the checks of the change lifecycle](#checks-of-the-change-lifecycle)). If there is no `origin/HEAD`, they use the merge base of the branch of `[change] base` with `HEAD`. If git cannot name this base, `check` prints a note and runs only the checks of one tree.

## Code ranges

| Range | Subject | Section |
| --- | --- | --- |
| SD101 to SD106 | References, links and evidence | [References and evidence](#references-and-evidence-sd101-to-sd106) |
| SD201 to SD205 | Document ids, requirement keys and documents in force | [Ids and keys](#ids-and-keys-sd201-to-sd205) |
| SD301 to SD306 | Front matter, types, statuses and sections | [Front matter, types and sections](#front-matter-types-and-sections-sd301-to-sd306) |
| SD401 to SD405 | Status changes, supersede links and locked text | [Status and locked text](#status-and-locked-text-sd401-to-sd405) |
| SD501 to SD508 | Adapters, harness files, configuration, evals and skills | [Adapters, harness, configuration and evals](#adapters-harness-configuration-and-evals-sd501-to-sd508) |
| SD601 to SD612 | Links, drift, evidence and quality | [Links, drift and quality](#links-drift-and-quality-sd601-to-sd612) |
| SD613 to SD617, SD621 to SD624 and SD626 | Test reports | [Test reports](#test-reports-sd613-to-sd617-and-sd621-to-sd624) |
| SD618 to SD620 | Proof levels and the proof debt | [Proof levels and the proof debt](#proof-levels-and-the-proof-debt-sd618-to-sd620) |
| SD625 | A `covers:` tag in a `draft` document | [A tag in a draft document](#a-tag-in-a-draft-document-sd625) |
| SD651 to SD655 | The system model: the export of the LikeC4 model and the code that its elements own | [The system model](#the-system-model-sd651-to-sd655) |
| SD641 to SD649 | The roll-up: summaries and pins | [Roll-up](#roll-up-sd641-to-sd649) |
| SD701 to SD704 | Budgets | [Budgets](#budgets-sd701-to-sd704) |
| SD705 to SD707 | Area budgets | [Area budgets](#area-budgets-sd705-to-sd707) |
| SD801 to SD807 | Requirement text | [Requirement text](#requirement-text-sd801-to-sd807) |
| SD901 to SD904, SD907 | Layers | [Layers](#layers-sd901-to-sd904-and-sd907) |
| SD905, SD906, SD910 to SD926 | Changes | [Changes](#changes-sd905-and-sd910-to-sd926) |
| SD943 | An approved artifact that changed | [An approved artifact that changed](#an-approved-artifact-that-changed-sd943) |
| SD944 | The proof of a record that the cases no longer match | [The drift of the proof](#the-drift-of-the-proof-sd944) |
| SD927 to SD935, SD941 | The acceptance record | [The acceptance record](#the-acceptance-record-sd927-to-sd935) |
| SD936 to SD940, SD942 | Invariants and deviations | [Invariants and deviations](#invariants-and-deviations-sd936-to-sd940) |

## References and evidence (SD101 to SD106)

| Code | Name | Severity | Meaning |
| --- | --- | --- | --- |
| SD101 | unresolved-reference | error | A `[[id]]`, `[[id#key]]`, `supersedes`, `depends-on`, `from` or `implements` value names no document, section or requirement. An accepted decision gives no SD101 for a reference in its locked text ([the checks of the change lifecycle](#checks-of-the-change-lifecycle)). |
| SD102 | unresolved-link | error | A Markdown link or image points to a path that is not in the git tree. An accepted decision gives no SD102 for a link in its locked text. |
| SD103 | evidence-missing | error | A `verified-by` path (in the front matter, or in the inline `<!-- verified-by: ... -->` marker of a requirement) is not in the git tree. |
| SD104 | ambiguous-reference | error | A reference names an alias that more than one document has. |
| SD105 | covers-unresolved | error | A `covers:` tag in a test file names no requirement. The document, the key or the requirement does not exist, or the id names a section. `check` does not report a tag that names the requirement of an `ADD` line of an `accepted` change, because `finish` writes the requirement later. A partial tag (`covers: partial <doc-id>#<key>`) follows the same rule. `check` prints one note for each such change, with the number of the skipped tags ([check](commands.md#check)). |
| SD106 | convention-unresolved | error | A pointer of `conventions` in spec-dna.toml names a document or a Markdown file that is not in the git tree. Or it names a section that the document or file does not have. |

## Ids and keys (SD201 to SD205)

| Code | Name | Severity | Meaning |
| --- | --- | --- | --- |
| SD201 | duplicate-id | error | More than one document has the same id or alias. |
| SD202 | id-removed | error | The head tree does not have an id of the base tree, and no document keeps it as an alias. The layer of the base document decides: a layer with `keep = "until-finished"` (the `intent` layer by default) allows the deletion. In a `forever` layer, only the field `was-type: note` or `was-type: change` allows it. This applies only to a document whose type in the base is `research`. The status gives no exemption. |
| SD203 | key-format | error | A requirement key in a sentence with a BCP 14 keyword is not a slug and not a legacy key. A key that is a template placeholder (`{{key}}`) gives SD306 only. |
| SD204 | key-duplicate | error | A requirement key occurs 2 times in one document. |
| SD205 | in-force-ended | error | A document in force in the base ends with no way of its type ([a document in force](types.md#a-document-in-force)). It is new in 0.9.3. |

`check` finds the document of the head by the id of the base document, else by one alias. SD205 reports these cases, when the change uses no way of the type:

- The document of the head has another type, and the change is no [type change that SD205 accepts](#a-type-change-that-sd205-accepts). Or it has no valid type, or its file became a symbolic link.
- The document of the head is in a layer that does not keep documents forever.
- A requirement of the base document resolves, after the aliases, to no requirement of a document in force of the same type in the head. With `[change] policy = "none"`, SD205 does not report this case.
- The document of the head has a status that is not in force and is not the way of its type. This includes an invalid status and no status. A decision with the status `superseded` needs an `accepted` decision, in a layer that keeps documents forever, that names it in `supersedes`, or that ends a [chain of replacements](#a-chain-of-replacements) from it. An intent as the successor does not count. Another type with the status `superseded` needs a document in force that names it.
- After a change of `spec-dna.toml`, the head does not hold the document in force ([the gate](#the-gate)).

These rules apply:

- A new id that 2 documents hold gives SD201 and no SD205, when SD201 is an error for each of them. If the base already had the duplicate, or SD201 is a warning or off, SD205 takes one holder: first one that has the id as its own id, then one of the same type in force. With a duplicate in the base, a file that still holds the document in force with its requirements ends nothing.
- A requirement name that 2 documents hold as an alias counts as lost.
- A requirement that an alias or a move brings from another document counts only with the text of the base. SD205 compares the text without the destinations of its links. A requirement in its own document stays in force, also with another text.
- A deletion gives SD202 and no SD205. With SD202 off in the base and in the head, it gives neither. Where the base has SD202 as an error and the head has not, it gives SD205. A deletion that only the new `spec-dna.toml` allows gives SD205.
- SD205 does not report a status that SD304, SD401 or SD402 reports as an error of the same run, for the same document. SD401 compares no states for an id that 2 documents hold, so it silences nothing there. A defect that the base already has does not silence SD205. A code that a rule sets to a warning or off does not silence it either. SD205 then reports the requirements that the status takes out of force. A requirement that leaves the document gives SD205 also then.
- The severity of SD205 is the stricter of 2: the base document under the configuration of the base, and the head document under the configuration of the head. A rule in `[rules]` still overrides each. Where a rule turns SD205 off on one side, the other side counts.
- A requirement leaves with no line only when the base and the head have `[change] policy = "none"`. An approval commit counts only when the base and the head have `approval = "branch"`, and only for an approver of the base.
- A `REMOVE` line clears SD205 only in the approved text of an `approved` spec, of a change whose intent is not `closed` in the base tree and in the head tree. The text is the text of the base tree. With `[change] approval = "branch"`, it is also the text at the approval commit of an approver. That commit must come before the first commit that removes the requirement, so a rework with 2 approvals passes.
- A `REMOVE` line clears only the requirement that it names in the base. A line that names another requirement does not clear this one.
- If the walk of the branch stops, no approval commit counts. The SD205 message for a requirement then ends with the reason. A shallow clone is such a stop ([ADR 0012](adr/0012-approval-in-the-branch.md)).
- A line that the branch adds after the approval does not count. The status `approved` that only the head holds does not count either. A line counts only with the hash of the requirement in the base tree: the hash that `spec-dna show` prints, or the hash of the same text without link destinations, as SD914 reads it. A line with another hash does not count.
- A file of the `intent` layer does not clear SD205 only because the diff has it. This is so also for a `draft` intent. In such a file, only a `REMOVE` line of an `approved` spec is a way.
- One diagnostic names all the requirements that one document takes out of force. It gives at most 3 `REMOVE` lines to copy, with the hash of the base.
- The diagnostic is on line 1 of the document of the head. If the head does not hold the document, it has the path of the base.
- Each SD205 is new.

### A type change that SD205 accepts

A document in force can change its type in these directions only. Each direction goes to a type with more checks, and no direction goes back.

| From | To |
| --- | --- |
| `procedure` | `rule`, `requirements`, `interface` |
| `requirements` | `rule`, `interface` |

SD205 does not read which command made the change. It accepts the change when the 2 trees show all of these:

- the head holds the document by its id, or by the old id as an alias after a move;
- the document is in force in both trees, in a layer that keeps documents forever, with the same status;
- each requirement of the base is in the head document, with the same key and the same hash (without link destinations);
- the body text matches the base. Each link destination is the base destination or the one that `spec-dna mv` writes for a rename of the diff, and the rest of the text is the same, apart from white space. The new type can add an ATX heading that it requires (SD305) and that the base did not have. The heading line holds the heading only.

The renames of the diff come from the 2 trees: a document at another path under its id or an alias; a section or a requirement that a new alias puts into another document; a file that is no document and has the same bytes at exactly 1 new path; a folder whose files all move to 1 new folder; and the relative links of a moved document itself. A file that the diff edits, or that git does not have yet, is no rename.

`spec-dna mv <doc> --type <type>` makes such a change ([mv](commands.md#mv)). A change by hand that meets the conditions passes too.

## Front matter, types and sections (SD301 to SD306)

| Code | Name | Severity | Meaning |
| --- | --- | --- | --- |
| SD301 | front-matter-syntax | error | The front matter is not in the supported YAML subset. |
| SD302 | front-matter-field | error | A known field has a value of the wrong kind. The `class` of an `intent` must be `routine` or `higher-risk`: another value, such as `small-fix`, gives SD302 (a small fix has no intent). A `was-type` value other than `note` or `change` also gives SD302. So does an `implements` value of an `intent` that is not one string. |
| SD303 | type-invalid | error | The `type` of a document is not valid. The `type` is unknown (the message names the new type of a type of 0.5). Or it does not match a single-type root, or it is not in the `types` list of the project. Or the document has no type: its front matter has none, its place gives none, and the root has no `default-type`. Or the type is valid only in the `intent` layer (`intent`, `spec` or `plan`), and the document is at another place. A type that no layer has also gives SD303, with the hint to run `spec-dna layer add`. For the type `summary`, the hint is `spec-dna layer add summaries`. The fix names that command only in a project that has a `[layers]` table. A project with no `[layers]` table keeps the fix of 0.7.1. In the first 3 cases (an unknown type, no type, and an intent-only type at a wrong place), the document has no valid type. It gets no SD304 for its status and no SD305 for the sections of a type, and no budget applies to it. |
| SD304 | status-invalid | error | After the `status-map` of the root applies, the status is absent, or the type does not allow it. The types `requirements`, `interface`, `rule`, `procedure` and `intent` use `draft` for a proposal. `proposed` is for a decision. On an `intent`, the message names `closed` for `rejected` and `research` for `done`. |
| SD305 | section-missing | error | A document has no section with a heading from one group of `required-sections` of the root for its type. The defaults are: decision `Decision Outcome` or `Decision`; rule `Rules`; incident `Summary` and `Root cause`; intent `Intent`, `Problem` or `Summary`; spec `Delta`; plan `Files`. |
| SD306 | placeholder-left | error | A template placeholder (`{{text}}`, from `spec-dna new`) is still in the document. |

## Status and locked text (SD401 to SD405)

| Code | Name | Severity | Meaning |
| --- | --- | --- | --- |
| SD401 | status-transition | error | A status moved back, or it left a final state. A spec or a plan that moves from `approved` to `draft` is the step back of a rework. Its message and its fix give the steps. Set `draft` in the commit of the edit. For that commit, skip only the hook that runs `spec-dna check`. Name the skip in the body of the commit. Make the approval commit next. Another document keeps the text "write a new document". |
| SD402 | superseded-without-successor | error | A superseded document has no active (or accepted) successor that names it in `supersedes`. A decision can also have a [chain of replacements](#a-chain-of-replacements). |
| SD403 | supersede-cycle | error | The `supersedes` chain returns to its start. |
| SD404 | depends-on-inactive | error | `depends-on` names a superseded or retired document. |
| SD405 | decision-locked | error | The locked text of a decision changed after the decision got the status `accepted`. The locked text is outside the amendment sections (`amendment-sections`, default `## Amendments`), the history sections and the live sections (`live-sections`, default `Status`). Its [links](#the-links-of-a-locked-text) are a part of it. |

### A chain of replacements

SD402 accepts a `superseded` decision when its successors lead to an `accepted` decision. Each link of the chain is a decision that names the link before it in `supersedes`. Each link but the last one has the status `superseded`, and the last one is `accepted`. SD205 reads the same chain as the way of a decision, and there the last link is in a layer with `keep = "forever"`. A cycle still gives SD403. The other types have no chain.

### The links of a locked text

SD405 makes 2 comparisons of the locked text of a decision that is `accepted` in the base ([ADR 0048](adr/0048-changes-of-a-document-in-force.md)):

1. The text without link destinations. A change of this text gives SD405 on line 1.
2. The text with its links: each destination, angle-bracket destination, title, anchor and query, and the rest of the line of a reference definition. A text in a code span or in a code block is no link here, so a change of it gives SD405 by comparison 1, on line 1. The message names the line of the first link that differs.

In both comparisons, a change of white space alone passes. In the second one, a destination passes when it is the destination of the base, or the one that `spec-dna mv` writes for a rename of the diff. A rename is a move of a document, a section, a requirement, a folder or a file. A section or a requirement is a rename only if its old document no longer holds it: an alias alone is no move. A section that leaves the pointer line of `mv` under its heading left it. A file that is not a document is a rename only if it has the same bytes at exactly 1 new path, and no file stays at its old path. Another form of the same path, such as `./a.md` for `a.md`, does not pass.

SD405 compares the decision that holds the id, also a decision with a `generated` marker. If 2 documents or none hold the id, it compares the decision at its old path, or else each new path that keeps the id as a name. Thus a duplicate id of the base (an SD201 that is not new) does not hide an edit.

A command writes only the destination of a rename in a locked text. `mv`, `history`, `index`, `upgrade`, `import` and `adopt` prove their result with these comparisons. A link that they leave as it was is in a note. If a locked link names a file that the diff edits and moves, keep the link. SD606 can report the old path, and an amendment section that cites the new path clears it.

These cases still pass:

- A rename in the same change puts the words of the new path or anchor into a destination.
- A reference definition in an amendment, history or live section gives a destination to a label of the locked text.
- A decision moves, and a link of its locked text stays as it was. The link can then name another file.
- The old document loses a section or a requirement, or turns into a stub, and another document claims its name with another text. SD405 reads this as a move and does not compare the 2 texts.
- A link destination of a requirement of another document in force can change, because SD205 compares the text without destinations.

## Adapters, harness, configuration and evals (SD501 to SD508)

SD501, SD502, SD504 and SD505 check the files that `spec-dna init` writes. These files are the adapters, the harness files of the Claude Code adapter ([harness.md](harness.md)) and, when `[harness] agents-skills` is set, the copies in `.agents/skills/`. SD506 checks the eval files ([evals.md](evals.md)). SD506 is new in 0.6.0. SD507 reports a skill that has no measured gain (new in 0.7.0). SD508 reports an advisor model in the configuration (new in 0.11.0).

| Code | Name | Severity | Meaning |
| --- | --- | --- | --- |
| SD501 | adapter-modified | error | A generated adapter (the line in `AGENTS.md` or `CLAUDE.md`, or the skill block) has a manual edit. A generated harness file of the Claude Code adapter has a manual edit, or text after its marker. These files are an agent file, a skill of the workflow pack, `REVIEW.md`, `model-team.md` and the model-team line of `CLAUDE.md`. An edited skill file of 0.6 (`spec-dna-intent`, `spec-dna-spec` or `spec-dna-plan`) also gives SD501: `init` keeps it and names it, and you delete it. A file with a harness marker that the configuration does not generate also gives SD501 when it has a manual edit. Delete the file, or delete its marker line to keep it as a file of the project. The scan covers `.claude/agents/`, `.claude/skills/` and `REVIEW.md`, but not the adapter skill `.claude/skills/spec-dna/SKILL.md`. With the key `agents-skills` set, `true` or `false`, the scan also covers the copies in `.agents/skills/`, at each level, also `none`. These copies give SD501: a workflow copy with a manual edit, and the adapter copy `.agents/skills/spec-dna/SKILL.md` with an edited block. With no key, `check` does not read that folder. |
| SD502 | adapter-outdated | error | A generated adapter differs from the adapter that this version generates. The multi-line block of an earlier version also gives SD502: `spec-dna init` replaces it with one line. A generated harness file or line of the Claude Code adapter differs from the text for the configuration. A `.claude/settings.json` entry of the harness is absent or different (the message names its JSON path). A file with a harness marker is no longer in the configuration, and it has no edit (`spec-dna init --reconfigure` removes it). The scan is the one of SD501. An old `checker.md` or `spec-writer.md` is such a file. So is the `fallback-advisor.md` of 0.10.4 with no edit: `spec-dna upgrade` removes it, and the message says so. `upgrade` keeps a symbolic link, and the message says that too. `CLAUDE.md` has a second model-team line (delete it). The skill lists the types of the layers. `spec-dna layer add` updates the skill, except a skill with a hand edit. The same code covers a copy in `.agents/skills/` when the key `agents-skills` is set. This is a copy of an old version, or a copy that differs from the text of the configuration. With `false`, each copy that has the marker and no edit gives SD502, and `spec-dna init` removes it. |
| SD503 | config-not-alone | error | The change edits `spec-dna.toml` and other files. A configuration change must be a change of its own. In a tree binary, a change of the pin line alone does not count. In each binary, `spec-dna.toml` also does not count in one case. In this case, it differs from the base only in these parts: the pin line, `[spec-dna-sha256]`, the names that `upgrade` adds to the list `skills` of `[harness]`, and the lines `return-states = []` and `card-agents = ["spec-dna"]`. Also, the base pins an earlier version. [Files that SD503 counts](#files-that-sd503-counts) lists the paths that do not count. |
| SD504 | harness-missing | error | A file that the harness of the Claude Code adapter or the copies need is absent. The code applies when `[harness]` has a level that is not `none`, or the key `agents-skills = true`. The file is an agent file, a skill of the workflow pack (`.claude/skills/spec-dna-<skill>/SKILL.md`), `REVIEW.md`, `.claude/agents/model-team.md` or the model-team line of `CLAUDE.md`. With `agents-skills = true`, it can also be a copy in `.agents/skills/`. The message for the adapter copy is `the generated file is absent (the copy of the adapter skill)`. A file at the path of one of these files, with no harness marker, also gives SD504. The reason is that spec-dna does not replace a file that it did not generate. The message gives the ways to fix it. Move the file, or set the role of an agent file to `none`. Or remove the skill from `skills`, or set `review-md = false`. |
| SD505 | harness-settings-invalid | error | `.claude/settings.json` of the harness of the Claude Code adapter is not valid JSON, or its root is not an object. A key that spec-dna writes into with a value of the wrong type also gives SD505 (the message names the key). `check` cannot compare the harness entries. |
| SD506 | evals-invalid | error | The table `[evals]` is in the configuration, and a `*.json` file directly in `[evals] dir` is not a valid eval, or the file `<dir>/check.sh` is absent. The message names the broken rule, and the target is its key (for example `task`, `fixture` or `checks`). The key `skill` takes the name of one of the 11 skills, or `agents-line`. `spec-dna eval run` uses the same rules. SD506 reads no text of `check.sh` or of a fixture, and no file in a subfolder. It is an error in each profile. It does not depend on `[change] policy` ([the checks of the evals](#checks-of-the-evals)). |
| SD507 | skill-unproven | warning | A skill in `[harness] skills` is off by default ([ADR 0023](adr/0023-default-skills-from-the-release-table.md)). The default of a skill follows the rule that `spec-dna skill list` shows. The rule uses the 7 skills of the design (D2), the verdict, and the constant of the release. `check` reports a skill of the 7 with the verdict `off` in each release. It reports a skill of the 7 with no verdict `on` when the constant needs the verdict `on`. It reports a skill outside the 7 unless its verdict is `on`. The verdict comes first from the newest result file of `eval run --ab` in `<[evals] dir>/results` that holds the skill. The next source is the table of the release ([evals.md](evals.md#the-verdict)). A file of a stopped run gives no verdict. The code needs no `[evals]` table. It is in no rule group. It is off in `lite` and `standard`, and a warning in `strict`. It is never an error. The diagnostic is on the line of `skills` in `spec-dna.toml`, and its target is the name of the skill. |
| SD508 | advisor-configured | warning | The entry `advisor` of `[harness.roles]` names a model ([ADR 0062](adr/0062-the-advisor-role-leaves-the-product.md)). Claude Code turns the advisor feature off on 2027-01-05 ([changelog](https://claude.com/changelog/claude-code-advisor-turns-off-by-default)), and spec-dna 0.11.0 writes no advisor file. The entry names a model when its `claude-code` value is not `none` and not `inherit`, and also when the entry has no `claude-code`, because 0.10.4 read that as `fable`. A table with no entry, an entry with `claude-code = "none"` and the key `advisor` of the entry `acceptor` give no SD508. The code needs a `[harness]` table with a level other than `none`: the level `none` writes no harness file, so the entry has no effect there. It is in no rule group. It is off in `lite`, and a warning in `standard` and `strict`. The diagnostic is on the line of the entry in `spec-dna.toml`: the line of the key `advisor` under `[harness.roles]` or of the header `[harness.roles.advisor]`, also if the name is quoted. It is on line 1 when the entry is a dotted key of `[harness]` or part of an inline `roles` table. Its target is `advisor`. To clear it, run `spec-dna upgrade` first, because it reads the entry to find the `advisorModel` that 0.10.4 wrote. Then remove the entry ([harness.md](harness.md#generated-files)). |

### Files that SD503 counts

SD503 reads paths only, with 2 exceptions. It reads the text of `spec-dna.toml` in a tree binary. It also reads this text for the edit of `upgrade` in each binary (see below).

SD503 compares the working tree with the base. With `--base`, it compares tracked files. Without `--base`, it also compares each untracked file that git does not ignore, except with `--staged`. It reads the content of no other file, and its lists do not depend on the harness level. One list depends on the key `agents-skills`, as the list below says. A manual edit of one of the files below does not count.

`check` does not examine a new `spec-dna.toml` (an adoption). SD503 does not apply if the base pins a version before 0.6.0. Thus one pull request can hold the configuration and the documents of an upgrade. A base from 0.6.0 keeps SD503, also for a change of the pin. The exceptions are a tree binary and the edit of `upgrade` (see below).

The edit of `upgrade` is the second exception, and it holds in each binary. `spec-dna.toml` does not count when these 2 conditions are true:

- Its text differs from the base text only in these parts:
  - the pin line
  - the table `[spec-dna-sha256]`
  - new names of the list `skills` of `[harness]`
  - the lines `return-states = []` and `card-agents = ["spec-dna"]` of `[harness]`
- The pin of the base is an earlier version than the pin of the head.

These rules also apply:

- The list `skills` must be on one line.
- Each old name stays, and each new name is the name of a skill (ADR 0025).
- Each of the 2 lines is a part of the edit only if the base text has no such line. The new line must also be in the table `[harness]`.

`upgrade` adds the 2 lines for a project with [agent files of its own](harness.md#agent-files-of-the-project). Another value of the key, a removed line and a line in another table keep SD503. A hook that runs `check` refuses each commit while the pin is older than the binary. Thus the upgrade is the first commit of a branch. With this rule, the same pull request can also hold other work.

Each of these cases keeps SD503:

- Another line of `spec-dna.toml` changes.
- The 2 pins are equal.
- The pin returns to an earlier version.
- A pin is not 3 numbers.

The compare reads `\r\n` as `\n`. The pin stays exact: a pin that differs from the version of the binary still stops `check` ([ADR 0019](adr/0019-limits-of-0-7-0-part-a.md)).

With `--base`, SD503 uses the same base as the change checks, so it does not count a merged pull request that edited `spec-dna.toml` ([commands.md](commands.md#check)).

A tree binary is a binary that the checkout of spec-dna itself builds. The binary is a tree binary when both facts are true:

- The file `Cargo.toml` at the top level of the git repository that holds `spec-dna.toml` has `name = "spec-dna"` in `[package]`.
- Its `version` is equal to the version of the binary that runs.

A `Cargo.toml` that is a symbolic link makes no tree binary, in the working tree and with `--staged`. The 2 modes read a link in different ways, and the target can be outside the repository. Thus SD503 then counts the pin line ([ADR 0019](adr/0019-limits-of-0-7-0-part-a.md)).

A tree binary needs no key. It reads the head tree: the working tree, or the git index with `--staged`. In a tree binary, SD503 does not count a change of the line `spec-dna = "..."` of `spec-dna.toml`.

For this, SD503 compares the text of `spec-dna.toml` in the base with its text in the head tree. The compare reads `\r\n` as `\n` in both texts. Thus a working tree with CRLF line ends and a base with LF line ends differ in the pin line only. A change of the line ends alone is no pin change.

If the 2 texts differ in the pin line only, `spec-dna.toml` has no change. A pin change with a document therefore gives no SD503. The document is the only counted file, and SD503 needs `spec-dna.toml` and another file. A change of any other line counts, as before. Thus a pin change with another line of `spec-dna.toml` and a document gives SD503.

A release binary in another repository never has this mode. The exact pin rule stays for each rule. A pin that differs from the version of the binary stops `check`, `finish` and `eval run` with exit code 3 ([ADR 0013](adr/0013-self-hosting.md)).

These paths do not count. Each one is a file that `init` writes with the configuration:

- `spec-dna.toml`
- The adapters: `AGENTS.md` (with its generated line of 400 bytes or fewer), `CLAUDE.md` and `.claude/skills/spec-dna/SKILL.md` (with the block of the disciplines).
- The files of the harness: `.claude/settings.json`, `.claude/agents/model-team.md` and `REVIEW.md`.
- The agent files: `.claude/agents/verifier.md`, `.claude/agents/acceptor.md`, `.claude/agents/Explore.md`, `.claude/agents/implementer.md` and `.claude/agents/code-simplifier.md`. The agent files of 0.5 also do not count: `.claude/agents/checker.md` and `.claude/agents/spec-writer.md`. So does the agent file of 0.10.4 for the advisor, `.claude/agents/fallback-advisor.md`.
- The skills of the workflow pack: `.claude/skills/spec-dna-brainstorm/SKILL.md`, `.claude/skills/spec-dna-specify/SKILL.md`, `.claude/skills/spec-dna-clarify/SKILL.md`, `.claude/skills/spec-dna-write-plan/SKILL.md`, `.claude/skills/spec-dna-execute/SKILL.md`, `.claude/skills/spec-dna-tdd/SKILL.md`, `.claude/skills/spec-dna-review/SKILL.md`, `.claude/skills/spec-dna-verify/SKILL.md`, `.claude/skills/spec-dna-finish/SKILL.md`, `.claude/skills/spec-dna-debug/SKILL.md` and `.claude/skills/spec-dna-post-mortem/SKILL.md`. The skill files of 0.6 for the names that ended also do not count: `.claude/skills/spec-dna-intent/SKILL.md`, `.claude/skills/spec-dna-spec/SKILL.md` and `.claude/skills/spec-dna-plan/SKILL.md`.
- The copies in `.agents/skills/`, only when the configuration of the head or of the base sets `agents-skills = true`. These copies are the adapter copy `.agents/skills/spec-dna/SKILL.md` and the file `.agents/skills/spec-dna-<skill>/SKILL.md` for each of the 11 skills above. The key of the base counts, so the commit that sets `false` and removes the copies gives no SD503. With no key, or with `false` in both, these paths count.
- The hook files: `.pre-commit-config.yaml` and `.husky/pre-commit`.
- The starter files of the evals, if the head configuration has `[evals]`: `<dir>/check.sh`, `<dir>/example.json`, `<dir>/fixtures/example/notes.txt` and `.github/workflows/agent-evals.yml`. `<dir>` is `[evals] dir`. Without `[evals]`, these files count.
- Each path whose file name starts with `spec-dna`, such as `.github/workflows/spec-dna.yml`. This rule has no folder limit, so a document `docs/spec-dna-notes.md` does not count.

Each other path that differs from the base counts. Examples are documents, code, lint configurations such as `.markdownlint-cli2.yaml`, `CODEOWNERS`, other workflows and a deleted file. A move gives 2 paths, the old path and the new path, because the diff has no rename detection.

## Links, drift and quality (SD601 to SD612)

| Code | Name | Severity | Meaning |
| --- | --- | --- | --- |
| SD601 | token-unresolved | warning | A bare `PREFIX-NUMBER` token with a configured legacy prefix names no document. |
| SD602 | anchor-missing | warning | A Markdown link fragment names no heading or requirement of its target. |
| SD603 | cross-repo-unpinned | warning | spec-dna cannot check a `<repo>:<id>` reference without a pinned index. |
| SD604 | depends-on-deprecated | warning | `depends-on` names a deprecated document. |
| SD605 | amendment-outcome | warning | New amendment text states a requirement, a BCP 14 keyword or a status word. |
| SD606 | cited-path-removed | warning | A document cites a file or a directory that the change removed or renamed. The message names the new path of a file with the same content. A link gives SD102 instead. `check` does not report a layer folder of changes (`docs/intent`) that held only change folders (with their files at any depth). Git has no empty folder. Thus `finish` removes the layer folder with the last change, and the next change goes into it again. |
| SD607 | cited-symbol-removed | warning | A document cites an identifier in an inline code span. The change removed the identifier from a file, and no other file that is not Markdown has it. If the file has exactly one new identifier, the message names it as a possible new name. |
| SD608 | requirement-unverified | warning | A requirement of an active `requirements`, `interface` or `rule` document has no evidence: no `verified-by` and no full `covers:` tag. A tag `covers: partial <doc-id>#<key>` is not evidence: the message names the first such tag, and the requirement still gives SD608. |
| SD609 | incident-unlinked | warning | An incident links no requirement, rule, decision or procedure. |
| SD610 | index-stale | warning | A generated index (`spec-dna index`) does not match its entries. A change added, removed or renamed an entry document, or changed its title or status, or edited the rows manually. |
| SD611 | decision-links-intent | warning | An accepted decision links an `intent` document in its locked text, or in `depends-on`. You can delete a finished intent (SD202 allows it), but you cannot remove the link from the locked text (SD405). SD611 does not report a link in an amendment, history or live section. SD901 reports it, so name the intent as plain text there. After `spec-dna finish` deletes the intent, the link is dead, and `check --all` names it in an [info line](#locked-references). [types.md](types.md#links-between-types) gives the link directions. |
| SD612 | link-into-change | warning | A document outside the folder of a change has a reference into that folder: a Markdown link or image, `[[id]]`, `depends-on`, `supersedes` or `from`. `spec-dna finish <slug>` stops on it at step 0 ([Stops of `finish`](#stops-of-finish)), late, in the pull request of the code. SD612 shows the same reference early. It reads the references and the exceptions of step 0. A stub, a generated index and the locked text of an accepted decision are not sources. It reports a reference that SD611 or SD901 reports in the same run (the same document, line and target) once, as SD611 or SD901. When SD901 is off (`lite`, or a rule), SD612 reports the reference. It is a warning in each profile, it is in no rule group, and the policy `none` does not disable it. The folder of a change exists with that policy too. `[rules] SD612` changes its severity. Name the change as plain text. It is new in 0.7.0. |

## Test reports (SD613 to SD617 and SD621 to SD624)

SD613 to SD617 are new in 0.8.0, SD621 is new in 0.8.1, SD622 to SD624 are new in 0.8.2, and SD626 is new in 0.10.4. They run only with a `[evidence] reports` key that is not empty, in each profile. `check` reads the reports only with `--reports`, and `finish` always reads them when the key is set ([Test reports](test-report.md)). They are in the rule group `reports`, so a rule for the group `evidence` does not change them.

In `lite`, each of them is off. A rule for the group `reports`, or for one code, enables them there. The tables give the severity in `standard`. In `strict`, SD616 is an error, and SD622, SD623 and SD626 are warnings. SD624 is an error in `standard` and in `strict`.

SD621 in `strict` is an error where [a documented setting of the runner](test-report.md#the-settings-that-give-a-strong-bind) removes each weak link of the tag, and otherwise a warning. A rule for SD621 or for the group `reports` gives its severity to each line.

| Code | Name | Severity | Meaning |
| --- | --- | --- | --- |
| SD613 | report-missing | error | No file matches `[evidence] reports`, or a report has no stamp (`<report>.stamp`). Run the tests with `spec-dna evidence run -- <test command>`, or run the tests, then `spec-dna evidence stamp`. |
| SD614 | report-stale | error | The stamp of a report names another code tree, or the bytes of the report changed after the stamp. A change of code makes a report stale. A change of Markdown, of the folder of a change or of `.spec-dna/` does not. A report that a table `[[evidence.scope]]` gives a scope goes stale only when a path of its scope changes, a path moves into or out of it, or its scope changes ([The table `[[evidence.scope]]`](config.md#the-table-evidencescope)); the message then says `scoped tree` and names the number of paths and the tables, and a stamp of the other kind or another scope gives its own message. For changed bytes, the message names the cause: a commit hook or a second test run wrote the report again. Run the tests with `spec-dna evidence run -- <test command>`. As an alternative, run the tests and `spec-dna evidence stamp` in one command line, or in one hook entry ([A hook that runs the tests](test-report.md#a-hook-that-runs-the-tests)). |
| SD615 | report-unreadable | error | spec-dna cannot read a report. The cause can be an empty file (0 bytes, or white space only), an unknown format or a parse error. It can be a `testsuite` whose `tests` count differs from its `testcase` elements (a cut file). It can be a file over 64 MiB, a `<!DOCTYPE` or a `testcase` inside a `testcase`. It can be a stamp with bad text (an unknown key, a key of the other kind or a value of another form). It can also be a report or a stamp that git tracks. A committed report can be a hand-written one. 0.8.1 reads a stamp of version 2 as bad text, so one tree must run one binary. |
| SD616 | requirement-unproven | warning | An active requirement has a full `covers:` tag and no `verified-by`, and the reports do not prove its test. No test case that binds to the tag passed, or a weak pass stands beside a skipped case of the name ([the proof](test-report.md#the-proof)). Where such a rule decided, the message names the `classname` of the case, and its `file` where the report has one. The message gives one reason, with the name of the case where it has one. One reason is a skipped case. Another reason is a tag that binds no case. The third reason is a tag whose failed cases each share their name with a case that did not fail. The report does not tell these cases apart. A failed case gives SD624 and no SD616 for the tag. With SD624 off, SD616 names the failed case, as in 0.8.1. The reasons of a tag with no bound case are `no-test`, `group`, `template`, `no-case`, `outside-tree` and `no-report` ([the reasons](test-report.md#the-proof)). It is a state code: `check --reports --all` shows it, and it is never new. It is an error in `strict`. |
| SD617 | change-unproven | error | The same fact for a requirement that a change adds or changes. It runs where SD916 runs: when the diff deletes the folder of the change, and at step 5 of `finish`. |
| SD621 | case-bound-by-name | warning | A full `covers:` tag has a weak bind: no full identity connects the case to the test, or the identity is not unique ([Test reports](test-report.md#the-weak-bind-sd621)). The bind counts, and the worst of all its cases decides. A weak pass also does not stand beside a failed or skipped case of the name, in the set or not ([the proof](test-report.md#the-proof)). The message names the tag, the test, the case, one cause and its solution. `no-identity`: spec-dna cannot read the identity from the lines of the test file. Add `case:"<case>"` if the case is the test under the tag. `not-unique`: another definition can build the same identity, or the `file` or `classname` names more than one file of the code tree. Rename one of them, or set the runner so that its report tells them apart (`case:` cannot help). `by-name`: the report or the project does not hold the field that connects the case to the test. Use [the setting that gives a strong bind](test-report.md#the-settings-that-give-a-strong-bind) where the runner has one. As an alternative, keep the `Cargo.toml` or `go.mod` above the test file. SD621 is a state code for each tag of an active requirement: `check --reports --all` shows it, and it is never new. For a tag of a requirement that a change adds or changes, it is new where SD617 runs. SD617 runs when the diff deletes the folder of the change, and at step 5.4 of `finish`. Thus a line that is an error stops `finish`, and in `standard` SD621 never stops a gate. With `--all`, the check of a change gives a second line of SD621 for the same tag. It is a warning in `standard`. In `strict`, the project can have no rule for SD621 or for the group `reports`. Then a line is an error only where a documented setting of the runner removes each weak link of the tag. Otherwise the line is a warning ([the level](test-report.md#the-weak-bind-sd621)). |
| SD622 | report-reused | warning | A plain stamp holds the line `reused`. When `evidence stamp` wrote this line, one of these facts was true. R1: an earlier stamp of another tree held the same bytes, and nothing wrote the report again. R2: a file of the code tree had a modification time later than that of the report. The report still counts as fresh, and its cases bind and prove as before. The message names the evidence: `reused stamp <tree>` or `reused file <path>`. Run the tests and the stamp in one step with `spec-dna evidence run -- <test command>` ([The kinds of a stamp](test-report.md#the-kinds-of-a-stamp)). A stamp of the kind `run` and a stamp of version 1 never give it. It is off in `lite`, and a warning in `standard` and `strict`, so it never stops `check` or `finish`. `finish` prints it as a note with the word warning. A rule that makes it an error stops `check`, and it stops step 5.1 of `finish`. It can be false: a touch of a code file with no change of its bytes gives it. It is new in 0.8.2. |
| SD623 | tag-above-group | warning | A full `covers:` tag stands above a group (`describe`, `context`, `suite`, `class` or a like block). Also, it binds no test case ([the test under the tag](test-report.md#the-test-under-the-tag)). The finding is on the line of the tag, also when the requirement has other proof, for example a second tag above a test. The message names the head of the group, for example `describe('Valves'`. Put the tag above each test of the group. As an alternative, add one tag with `case:"<name>"` for each case of a test that a loop declares. The rule does not change: a tag above a group binds no case. Thus a requirement whose only tag is a group tag has SD616 or SD617 with the reason `group` as well. SD623 runs with `check --reports` and at step 5 of `finish`. At `finish`, a warning is a note of the result, and an error stops it. It reads the reports only. With no fresh report at all, each tag has the reason `no-report`. A tag in a file outside the code tree has the reason `outside-tree`. SD623 gives nothing for these 2 reasons. With a fresh report, a group tag gets SD623 also when no case of any report names a test of its file. It is off in `lite`, and a warning in `standard` and `strict`. It is new in 0.8.2. |
| SD624 | requirement-failed | error | An active requirement has a full `covers:` tag and no `verified-by`. A test case that binds to the tag failed in the report ([the proof](test-report.md#the-proof)). This is so also when another case of the requirement passed. It is also so for 2 other kinds of case. One kind is a case of the test that runs under a second name (a subclass or an import). The other kind is a case of the same name in another file. The message names the requirement, the case, its `classname` and its `file` where the report has them, and the tag. Fix the test or the code, then run the tests again. As an alternative, add `<!-- verified-by: <path> -->` for a check by a person. SD624 replaces SD616 for that tag, and it is in the group `reports`. These cases stay SD616, and SD617 does not change. The cases are a skipped case, each reason of a tag with no bound case, and a tag with a shared set. A shared set exists when each failed case of the tag shares its name, in one report, with a case that did not fail. Also, the report does not tell these cases apart. 2 tests with one name give a shared set. A different `classname` or `file`, the projects of one Playwright test and a wildcard tag give none. A failed row of a parameterised test and a failed subtest give SD624: their names differ. SD624 runs with `check --reports`. At step 5 of `finish`, it stops on the same findings that the diff mode reports. In these findings, the result adds or changes the requirement itself. Or the diff touches the test file of the tag or the file of the failed case. The check of the result also counts an error that the result adds. SD624 is off in `lite`, and an error in `standard` and `strict`. A rule for the group `reports`, or for SD624, lowers its severity. With SD624 off, the tag gives SD616 as in 0.8.1. It is new in 0.8.2. |
| SD626 | tag-file-without-report | warning | A test file holds a full `covers:` tag, and no case of a fresh report names the file. Also, no tag of the file binds a case. An example is a shell test that writes no report. The tags of the file prove nothing, also when another tag proves the requirement. There is one finding for each file. It is on the line of the first tag that names a requirement the reports check, and the message lists the ids of these requirements. Make the tests of the file write a report that `[evidence] reports` matches, and add `case:"<name>"` to the tag where the file has no test that spec-dna reads ([the way out for a shell test](guides/test-reports.md#a-test-that-writes-no-report)). As an alternative, add `<!-- verified-by: <path> -->` for a check by a person. SD626 runs with `check --reports` and at step 5 of `finish`. At `finish`, a warning is a note of the result. It is off in `lite`, and a warning in `standard` and `strict`. It is new in 0.10.4. |

- SD623 is always new, as SD613 to SD615: the base has no report, so it has no bind. Its path is the test file, and its target is the requirement of the tag.
- SD626 is no state code, and it is no always-new code. Its path is the test file, and its target is the list of the requirement ids. The base has no report, so the gate calls each SD626 new. `check` keeps it new only where the diff touches its test file, or where a change of `spec-dna.toml` raises SD626 to an error, turns the reports on, or changes `[evidence] reports`, `[evidence] tests` or `[[evidence.scope]]`. A change of `tree-exclude` alone does not make it new. With `--all`, or with no base, `check --reports` reports each SD626. A state code is never new, so SD626 would show only with `--all`, and a new tag file with no report would pass the diff mode in silence. Thus SD626 is a code of its own.
- SD626 gives a finding for a file when each of these facts is true:
  - At least one report is fresh, and the file is in the code tree. With no fresh report (`no-report`), SD613 to SD615 say the cause, and SD626 gives nothing. For a file outside the tree (`outside-tree`, for example by `tree-exclude`), SD626 gives nothing, and SD616 says it only where the tag is the sole proof of the requirement.
  - Each full tag of the file binds no case. A tag that binds a case, also a weak one (SD621), ends the finding: a case of a report holds the test of the file.
  - No case of a fresh report names the file. A case names a file in one of these ways, and a case with a `file` and a `classname` can name 2 files: its `file` names it ([the path rule](test-report.md#a-case-of-another-file)); its `classname` is a full locator that names it (a path with an extension, a dotted name, a binary id or a folder path); or its `classname` is the stem of the file, the base name of the file or the name of its folder. A title that is none of these, and a case with no `classname` and no `file`, name no file.
  - At least one tag of the file is full and names an active requirement of the tree that has no `verified-by`. A tag of a draft document, a tag that names no requirement (SD105) and a partial tag count for nothing. Thus a `verified-by` on the requirement clears the finding.
- A rule for the group `reports` covers SD626. For example, `reports = "error"`, which 0.10.3 accepts, makes it an error in `check --reports` and at `finish`. A tree that was clean with such a rule can get a new error.
- A file that a report names, where no case binds to the tag, is no SD626. SD616 or SD617 reports it with its reason, as in 0.10.3, when the requirement has no other proof. SD626 does not repeat it. A requirement with only a tag in a file that no report names has SD616 and SD626 together with `check --reports --all`, as a requirement with only a group tag has SD616 and SD623.
- Limit: SD626 reads the reports, so `check` without `--reports` gives nothing, as 0.10.3 does. A report of a runner that writes only titles or words as `classname` names no file, unless a word is the stem, the base name or the folder of the file. A test file of that runner whose tag binds no case, for example a test that no run collected under that name, then gets SD626 although the report holds cases of the file. The message says that no case names the file. Add the path as the `file` of the case, or set the runner as [the settings that give a strong bind](test-report.md#the-settings-that-give-a-strong-bind) say.
- Limit: a tag above a `describe` in a report with the default titles of jest-junit gives SD623 and SD626 on the same line. The advice of SD626 to write a report is wrong there, because a report exists and no case names the file. Follow the advice of SD623.
- Limit: a file with no extension, such as `tests/valve`, is not a path for a `classname`, so a case with the `classname` `tests/valve` does not name it, and the file still gets SD626. A report in the line format with the path of the file clears it.
- Limit: `finish` prints one note for each file with SD626 in the whole tree, also for a file that the change does not touch. The gate of the diff mode does not apply to the note.
- SD624 is no state code. With `--all`, or with no base, `check --reports` reports each such requirement, and an error fails it. In the diff mode, the base has no report, so the gate calls each SD624 new. `check` keeps it new only in these cases:
  - The change adds or changes the requirement itself, against the base (the text of the requirement, not its document).
  - The requirement becomes eligible: its document turns active, or it loses its `verified-by`.
  - A change of `spec-dna.toml` raises SD624, turns the reports on, or changes the report or test files that it reads.
  - The diff touches the test file of the tag or the file that holds the tag. The file of the failed case also counts, where the report has one.

  `finish` applies the same rule to the result that it would write. A requirement that the delta adds or changes counts. A requirement that stays as it is counts only through its test or its tag. Thus a commit that touches none of them does not stop on a failed test of another area.

  SD624 reads a path of a case file as the binder reads it. The `..` and `.` segments go. An absolute path is the file of the code tree that it ends with. The diff is the diff of the base of the gate, with or without a change policy. A requirement that a change adds or changes also gives SD617 for the same failed case.
- SD613, SD614, SD615 and SD622 report the state of the files on the disk. The base has no report, so each of them is new. The path of the diagnostic is the report. SD613 for a missing file has the path `spec-dna.toml`.
- SD613 to SD615 give the cause. When no report is fresh, each full tag is unbound, so SD616 and SD617 still report in the profile that has them on. Thus a setting that makes SD613 to SD615 a warning or turns them off does not make an unproven requirement pass. A report that is in no root takes the severity of the project for SD613 to SD615. The requirement keeps the severity of its own root.
- A `verified-by` record is a check by a person. The reports do not apply to it, so a requirement with a `verified-by` gives no SD616, no SD617 and no SD624.
- A tag that binds no case gives SD616 or SD617 with its reason ([Test reports](test-report.md#how-a-tag-binds-to-a-test-case) gives the rule):
  - `no-test`: the tag stands above no test. Put it on the line above one test.
  - `group`: the tag stands above `describe` or a class. Put it above each test of the group, or add `case:"<name>"`. SD623 names such a tag, also when the requirement has other proof.
  - `template`: the test has a template name. Add `case:"<name>"`, or `case:"<text>*"` for all the rows (a name that starts with the text).
  - `no-case`: no case names the test in the file of the tag. Check the name or add `case:"<name>"`. With a `case:` wildcard, no case of the test file has a name that starts with the text before the `*`.
  - `long-name`: no case names the test. But a case fits the test file and holds the name of the test. Its name has more than 256 characters or more than 32 separators. For such a case, spec-dna binds only the whole name. Add `case:"<name>"`.
  - `outside-tree`: the test file is not in the code tree. Run `git add`, the tests and `spec-dna evidence stamp`.
  - `no-report`: no report is fresh.
- A case that names the test is another test only when one of these is true ([A case of another file](test-report.md#a-case-of-another-file)):
  - A field differs, and the report and the built identity both hold that field in full.
  - Its `file` names another file.
  - spec-dna finds its test in another file.

  Such a case gives no SD621, and it does not prove the tag. Beside a weak pass it can still make the tag read failed or skipped ([The proof](test-report.md#the-proof)). Each other case stays in the set of the tag ([The rule of a bind](test-report.md#the-rule-of-a-bind)).
- SD608 and SD916 keep their meaning: no tag and no `verified-by`.

## Proof levels and the proof debt (SD618 to SD620)

These codes are new in 0.8.0. They are in the rule group `proof`, so a rule for the group `evidence` or `reports` does not change them. In `lite`, each of them is off. A rule for the group `proof`, or for one code, enables them there. The tables give the severity in `standard`. [Proof levels and the proof debt](config.md#proof-levels-and-the-proof-debt) describes the states and the marker.

| Code | Name | Severity | Meaning |
| --- | --- | --- | --- |
| SD618 | proof-owed | warning | An active requirement has a proof debt (`<!-- proof-owed: <reason> -->` with a reason of the list) and no evidence. It replaces SD608 for that requirement. It is a state code: `check --all` shows it, and it is never new. It is a warning in `strict` too. |
| SD619 | proof-owed-invalid | warning | The reason of a `proof-owed` marker is not `manual`, `environment`, `external` or `pending`. The code also reports an active requirement that has the marker and has evidence (a `covers:` tag or a `verified-by`). It is an error in `strict`. The marker of an invalid reason is no debt, so the requirement keeps SD608. |
| SD620 | proof-not-reliable | error | With `[evidence] reports` and `[evidence] reliable-for`, a requirement that a covered change adds or changes passed fewer times than `[evidence] reliable-runs`. It runs where SD916 and SD617 run: when the diff deletes the folder of the change, and at step 5 of `finish`. |

- SD618 and SD619 run on a marker. No key turns them on. The marker is an act of the author on one requirement, as `verified-by` is.
- SD620 runs only when `check` reads the reports (`--reports`) and `reliable-for` covers the change. A requirement with no passed case gives SD617 or SD916, not SD620. When SD617 is off, a requirement with a tag and no passed case gives SD620. A requirement with a `verified-by` record and a tag whose bound case failed, was skipped or passed too few times gives SD620 too. A `verified-by` record with no tag is exempt.
- A debt is never proof. SD916, SD617 and SD620 stop `finish` for a requirement that has a debt, as they stop one that has none.

## A tag in a draft document (SD625)

SD625 is new in 0.10.4. The evidence gate (SD608 and the codes of the reports) runs only for a document with the status `active`. A document of requirements with the status `draft` is skipped, so a `covers:` tag in it proves nothing yet. After `spec-dna finish`, a document that got `ADD` lines can still be `draft`, because `finish` changes no status. In 0.10.3, `check --reports` printed a note with the count of covered requirements in draft documents, and `status` printed the line `drafts:` with the same count. Plain `check` and `finish` said nothing, and no message named the document. Since 0.10.4, SD625 names it in `check`, and `finish` and `status` name it too.

| Code | Name | Severity | Meaning |
| --- | --- | --- | --- |
| SD625 | draft-evidence-unchecked | warning | A `draft` document of the types `requirements`, `interface` or `rule` holds at least one requirement that a full `covers:` tag names. Its evidence is not checked while it is `draft`. |

- The rule gives one warning for each document, on the line of the first requirement that a full tag names. The message names the document, the count of such requirements and the first one. A requirement with 2 tags counts once. A partial tag (`covers: partial`) does not count. A `verified-by` record does not count either: the rule reads the tags only, and it reads no report. `[evidence] tree-exclude` removes no tag from SD625, and none from the count of the line `drafts:` of `status`.
- The fix is to set `status: active` in the front matter of the document when its requirements need evidence. SD608 then reports each requirement that has no test, and the codes of the reports apply to it. To keep the document `draft`, set `SD625 = "off"` in `[rules]` or in `rules` of a root. The profile `lite`, set for the project or with `profile` of a root, turns it off too.
- SD625 is in no rule group. It is off in `lite`, and a warning in `standard` and `strict`, because a new rule is a warning ([ADR 0003](adr/0003-distribution.md)). A rule `SD625 = "error"` makes it an error, and the error can stop `finish` at step 5 when the `ADD` lines bring the first full tag to a draft document. A rule for the group `evidence` or `reports` does not change it. It needs no key and no report.
- It is no state code. Its fingerprint is the code, the document and the target, which is the id of the document. In the diff mode, it is new when the base has no SD625 for the document, for example in the pull request that adds the first tag, or the pull request of `finish`. A later tag in the same document is not new. A moved document is compared under its old id, the target too, so `mv` of a draft document that has the tag gives no new SD625. `check --all` shows each SD625 of the tree. With more than 10 warnings of SD625 in a run, the text output gives one count line, ``warning SD625 draft-evidence-unchecked: <n> in <m> documents (`check --json` lists them)``.
- `finish` prints a note that names each document that got `ADD` lines and is `draft` in the result, with the count of added requirements, whatever the evidence is ([finish](commands.md#finish)). A requirement with a `verified-by` marker and no tag is in the note, but SD625 gives nothing for it, so `check` is then silent. `status` names the documents of its line `drafts:`, also when SD625 is off ([status](commands.md#status)). `check --reports` still gives its note with the count ([check](commands.md#check)).

## The drift of the proof (SD944)

SD944 is new in 0.11.0 ([ADR 0059](adr/0059-proof-entries-hold-a-count-and-a-hash.md)). A `[[proof]]` entry of a record of the new form holds the count of the cases that passed and one hash of their names, as `accept` bound them. SD944 says that the tree binds other cases now.

| Code | Name | Severity | Meaning |
| --- | --- | --- | --- |
| SD944 | proof-drifted | warning | For a requirement, the count or the hash of the bound cases that passed differs from the entry of the record. The message names the requirement, the count of the record and the count now. When the counts are equal, it says that the hash of the names differs. |

- It compares the same set that `accept` writes: for each requirement of the change (SD916), the different names of the bound cases that passed in at least one report, over each full tag of the requirement. A parametrized test with 3 cases gives 3. A rerun that repeats some cases, a second report of the same cases and the order of the reports do not change the set, and 2 bound cases with one name count once. It reads the reports, so it runs only with `check --reports`, a `[evidence] reports` key and a code that reads the reports on: a code of the group `reports` other than SD944, or SD620 (group `proof`). SD620 is on by default in `standard` and `strict`, so a project that turns off the 10 other codes of the group `reports` still gets SD944. It must turn off SD620 too, or the group `proof`. `check` without `--reports` gives nothing.
- It reads a record of the new form only. A record of the older form lists the names, and it is read as in 0.10.4 with no compare. A requirement that is in the record and not in the set now, or in the set and not in the record, gives no SD944.
- It reads a record in the folder of a change that the diff adds or changes, as SD928 does. The archive file of a finished change is not read, and a record that the diff does not touch is not read. A record in the diff is new, so each SD944 is new. `check --all` reads the same records.
- The text says that the test reports hold the names, and it gives the way out: delete the record, commit, and run `spec-dna accept <slug> --brief` again, or ignore the warning when the change of the cases is meant. A second `accept` on the record keeps its old `[[proof]]` entries, and `spec-dna next` shows no acceptor step for an accepted record, so neither clears the warning. As a warning, SD944 gives the exit code 0 for `check`.
- It is in the group `reports`. It is off in `lite`, and a warning in `standard` and `strict`, because a new rule is a warning ([ADR 0003](adr/0003-distribution.md)). A rule `SD944 = "off"` or `reports = "off"` in `[rules]`, or `profile = "lite"` for the project, turns it off. The same rule or profile in a root turns off the warning of `check` for a record in that root; the notes below stay. A rule `SD944 = "error"` makes it an error, and then `check --reports` fails on it.
- `finish` prints one note for each such requirement, and does not stop for it. A second `accept` on a record that exists prints one note for each such requirement before it writes. The notes need the reports too. They stop only where SD944 is off for the project (`[rules]` or `profile`) and for each root. A rule or a profile of one root does not stop them: `check` is silent for a record in that root, and `finish` and a second `accept` still print the note.
- Limit: the count and the hash say that the cases changed, not which case. The names are in the test reports. A report that is stale or missing makes the tree bind no passed case, so it also gives SD944 (and the codes of the reports give their own errors).
- Limit: `accept` writes `hash` in lower case. SD928 accepts a `hash` that a person edited to upper case, and SD944 then reports the entry, also when the cases did not change.
- Limit: 0.10.4 reads a record of the new form as not valid (SD928, unknown key `count`). A tree that pins 0.10.4 cannot read such a record: run 0.10.4 only on trees that hold records of the old form, or upgrade.

## The system model (SD651 to SD655)

SD651 to SD655 are new in 0.12.0 ([ADR 0063](adr/0063-the-system-model-is-a-likec4-export.md)). They run only when `spec-dna.toml` has the table `[system]` ([config.md](config.md#the-table-system)), and only when at least 1 of them is on. With no table, `check` does no work for them, so a tree gives the output, the exit code and the timing of 0.11.0. They need no option. They read the export and its stamp from the disk, and the tracked files from the git index, as the codes of the test reports read the disk. `check` never starts LikeC4 or Node. CI must run `spec-dna system build` before `check`. With `[system] tracked = true`, CI can run `spec-dna system build --check` instead.

They are in the rule group `system`. Each is a warning in `standard` and `strict`, because a new rule is a warning ([ADR 0003](adr/0003-distribution.md)). Each is off in `lite`. A rule for the group `system` or for a code in `[rules]` sets them, also in `lite`. A rule that makes a code an error makes `check` exit with 1 when it finds the code. A rule key is a group or a code: no key takes the name of a code.

| Code | Name | Severity | Meaning |
| --- | --- | --- | --- |
| SD651 | system-export-stale | warning | The export or its stamp is missing. Or the stamp names other sources than the sources of `[system] model` now, or another LikeC4 version than `[system] likec4`, or other bytes than the export has. Run `spec-dna system build`. |
| SD652 | system-export-unreadable | warning | The export is not UTF-8 text or not valid JSON, or it has no object `elements`, or an element has no string `id` or no string `kind`. Or the stamp is not in the form that `system build` writes. Or the export or the stamp cannot be read (for example it is a folder, a loop of symbolic links or a file with no permission to read), or it is above 64 MiB. |
| SD653 | system-unowned-code | warning | A tracked code file is owned by no element, it is not in the folder `[evals] dir`, it is not the script of `[system] command`, and no glob of `[system] ignore` matches it. There is 1 finding for each top directory. |
| SD654 | system-path-shared | warning | 2 elements with the same parent own the same tracked file. There is 1 finding for each pair. |
| SD655 | system-glob-empty | warning | An element has `paths`, and its globs match no tracked file. |

- SD651 and SD652 give at most 1 finding for a run. The first cause of this list wins. (1) The export is absent: SD651. (2) The stamp is absent: SD651. (3) The export or the stamp cannot be read (for example it is a folder, a loop of symbolic links or a file with no permission to read), or is above 64 MiB: SD652. `system build` does not repair a folder, a loop of symbolic links or a file with no permission to read, so remove that path first. A link is read as the file that it names. (4) The stamp is not in the form that `read_stamp` reads: SD652, on the stamp. (5) The export is not UTF-8 text or not valid JSON, has no object `elements`, or has an element with no string `id` or `kind`: SD652. (6) The stamp `likec4` differs from `[system] likec4`: SD651. With no key `likec4`, `check` skips this step. (7) The stamp `export` differs from the hash of the bytes of the export, for example after an edit by hand: SD651. (8) The stamp `sources` differs from the hash of the sources now: SD651. A hand edit that breaks the JSON gives SD652 and not SD651. The message of SD651 names the cause and says `run spec-dna system build`.
- SD653, SD654 and SD655 run only when steps (1) to (8) give no finding: the export is fresh and readable.
- All 5 codes are always new, as SD614 is: the base has no export, so the gate calls each finding new, with a base and with none. No code of the group is a state code. The fingerprint is the code, the document and the target.
- The path of SD651 and SD652 is the export, or the stamp for step (4). The path of SD653, SD654 and SD655 is `spec-dna.toml`. Each finding is on line 1. Thus `check` prints SD653, SD654 and SD655 in the order of the code.
- An element owns the paths that its metadata `paths` names: a string or an array of strings. A glob is from the root of the repository, and the name of a folder owns each file below it. A leading `./` is not special, as in `[[evidence.scope]]`: `./src/**` matches no path, so the element gets SD655. A glob that is no path from the root (empty, with a leading `/`, with a `\` or with a `..` segment) matches no path. An item of an array that is no string is ignored. A value of another type (a number, a boolean or an object) is ignored, and the element then has no `paths`. A relation that has no string `source.model` or `target.model` is ignored too.
- A code file is a tracked file with one of these extensions, in any letter case: rs, go, py, js, mjs, cjs, ts, tsx, jsx, java, kt, kts, swift, c, cc, cpp, cxx, h, hpp, cs, rb, php, scala, ex, exs, erl, hrl, clj, hs, ml, mli, lua, sh, bash, zsh, sql, proto, vue, svelte, dart, zig and nim. A file whose name is only a dot and an extension, such as `.rs`, is no code file. A tracked file is a file in the git index: a file that git does not track yet is not one, and a tracked file that is deleted in the working tree still is. A submodule is no file.
- SD653 has 1 finding for each top directory (the first segment of the path, or `.` for a file at the root). The message gives the count and the first 3 paths in sorted order. The target is the top directory. The globs of `[system] ignore` match with the rule of a folder name: `lib` skips each file below `lib`. A leading `./` of such a glob is removed.
- The extensions of a code file, in upper or lower case: `rs`, `go`, `py`, `js`, `mjs`, `cjs`, `ts`, `tsx`, `jsx`, `java`, `kt`, `kts`, `swift`, `c`, `cc`, `cpp`, `cxx`, `h`, `hpp`, `cs`, `rb`, `php`, `scala`, `ex`, `exs`, `erl`, `hrl`, `clj`, `hs`, `ml`, `mli`, `lua`, `sh`, `bash`, `zsh`, `sql`, `proto`, `vue`, `svelte`, `dart`, `zig`, `nim`.
- SD653 reads the last name of the path, and the text after its last dot is the extension. A file with another extension is no code file (`data.json`, `notes.md`, `a.rs.bak`). A file with no extension is no code file (`Makefile`, `lib/README`). A name that is only a dot and an extension is no code file (`.sh`). A file at the root is a code file if its extension is in the list: `main.go` gives a finding in the group `.`. A name that has a stem and a dot, such as `.hidden.rs`, counts.
- SD653 does not count a file in the folder `[evals] dir`, and only when `spec-dna.toml` has the table `[evals]`. `init` writes the starter evals there, with a file such as `evals/check.sh`. The folder is a path from the root of the repository, so `evals2/x.py`, `evals.py` and `lib/evals/x.py` count. With no table `[evals]`, the folder `evals` is a folder like each other. The globs of `[system] ignore` skip more files. SD653 does not count the script that `[system] command` names either, when the value has a `/`: the path is compared after the parts `.` and the empty parts go and the parts `..` are resolved (`./tools//x.sh` and `tools/../tools/x.sh` name `tools/x.sh`), an absolute path counts if it is inside the root of the repository (the path is resolved, so if its last part is a tracked symbolic link, SD653 skips the file that the link names and still reports the link; a relative path is not resolved, so it skips the link itself), and a value with no `/` names a program on `PATH` and no file. Another file in the same folder still counts. The element that owns the script by `paths` still owns it. SD654 and SD655 read each tracked file, so this folder counts for them.
- SD654 compares the parents. The parent of an element is its id without the last dotted segment, so `shop.api` has the parent `shop`. An element with no dot has no parent, so 2 top elements that own the same file conflict. A parent and its child never conflict, and elements with different parents never conflict. There is 1 finding for each pair, not for each file. The message gives the count of the shared files and the first path. The document of the finding is the first id, and the target is the second id. 3 siblings that share a file give 3 findings.
- SD655 reads all tracked files, not only the code files. An element with no `paths`, or with an empty array, gets no finding.
- The findings come in the order of the code, then the id of the element, then the path. `check` prints them in its usual order.
- One pass reads the tracked files once. A tree of 20,000 files and 200 elements takes less than 2 times the time of `check` with no table `[system]`.
- Limit: `check --staged` reads the export and the sources from the working tree, not from the index. Limit: the checks compare the files, not the meaning of the model. The glob of an element can match a file that the element does not use.

## Roll-up (SD641 to SD649)

The codes SD641 to SD645 are new in 0.8.0. The codes SD646, SD647 and SD648 are new in 0.8.1. The code SD649 is new in 0.8.2. They are in the rule group `rollup`, so a rule for the group `budgets` does not change them.

The codes read each `summary` document, and each `system` or `product` document that has the field `rests-on` ([types.md](types.md#summary)). A tree with no such document gives none of them. In `lite`, each of them is off. A rule for the group `rollup`, or for one code, enables them there. The tables give the severity in `standard`.

| Code | Name | Severity | Meaning |
| --- | --- | --- | --- |
| SD641 | summary-stale | error | A pin no longer holds. Its text changed, or its target was removed or is not active. Or the target is no longer in the frontier of the document, which could hold it before. This occurs in 3 cases. The target moved to another area, a summary of a sub-area now stands for it, or a `system` document lost its `rests-on`. For a pin to a decision: the text in force changed (a new amendment), or the decision is no longer `accepted`. The message names the successor of a `superseded` decision. |
| SD642 | summary-incomplete | error | An item of the frontier has no pin. Such an item is a new requirement, a requirement that became active, a new accepted decision, or a new summary of a sub-area. A research document of the frontier with no pin gives SD647. |
| SD643 | pin-invalid | error | A pin is not valid. It is not in the pin form, or it is ambiguous. It names a document of the same or a higher level, or it names a section and not a requirement. Or it names a target that no frontier can hold. Such a target is a whole document of another type, such as a requirements document with no key. It is also a decision or a research document of a layer that `rolls-up` does not name. A requirement of a document outside the source layers is such a target too. Or the pin is in a document of another type than `summary`, `system` and `product`. |
| SD644 | summary-no-area | error | The path of a summary names no folder of a source layer: the layer `requirements`, or a layer that `rolls-up` names ([config.md](config.md#the-key-rolls-up)). |
| SD645 | summary-repinned | warning | Against the base, the set of pins of a document changed, and its text did not. The set compares the resolved targets and the hashes. A pin that `refresh` rewrites from an alias to the canonical id is no change. A `system` or `product` document that had `rests-on` in the base and lost it, with the same text, gets SD645 too. The removal is a repin, and it ends the SD641 of that document. SD645 shows the claim of `spec-dna refresh <id> --holds`. It needs a base: with no base, it gives no finding. |
| SD646 | summary-rests-on-nothing | warning | A summary, or a `system` or `product` document with `rests-on`, has no pin and an empty frontier, and another roll-up document pins it. The finding is on the document that has no pin, and its target is the document that pins it. Thus each such document gives one finding. SD646 runs only where SD641 and SD642 are silent. Add a source to its area. A source at the root of its layer is in no area. Move it into a folder of the area with `spec-dna mv`, also when `rolls-up` names its layer. Add the layer of the sources to `rolls-up` if it is not there. After a change that removed the last item of the area, keep the text of the summary true. For a `system` or `product` document, the message keeps its advice. Add the layer of the sources to `rolls-up`, or add a source to its area. |
| SD647 | summary-note-changed | warning | A pin to a research document no longer holds: the note changed, was removed or left the frontier. The code also reports a research document of the frontier that has no pin. A changed note does not make a normative text wrong. Thus the code is a warning in `standard` and `strict`, and `context` does not mark the summary as stale. A removed note gives SD647 when 2 conditions are true. The key `rolls-up` names the layer of the note. Also, the base tree has a research document at that id, or the layer of the id has only the type `research`. With no key, or with a key that does not name that layer, a removed note gives SD641, as in 0.8.0. With no base, a removed note of a layer that has other types gives SD641. |
| SD648 | summary-applies-to-unmatched | warning | An entry of `applies-to` in the front matter of a summary matches no tracked file, or it is no path of the repository. Such an entry is empty, it starts with `/` or has a `\`, or it has a `..` segment. An untrimmed space does not change the result. `context --path <file>` serves a summary for the files that its `applies-to` matches ([the summary of a source file](commands.md#the-summary-of-a-source-file-4-rules)), so such an entry has no effect. SD648 reads each `summary` document, also one that has no pin. A glob matches the whole path. A plain value is a file, or a folder and all files below it. |
| SD649 | summary-no-pin | warning | A `summary` has no pin and an empty frontier, and no roll-up document pins it, so `context` serves an empty summary. An example is an area whose requirements are all drafts. The message names one of these reasons. The first is `each requirement under it is a draft` (or `each document under it is a draft`, where a document of the area has another type). The second is `no document under it has an item to pin (status: <list>)`, with the statuses of the documents under it. The third is `no document of a source layer is in its area`. In the last case, the message also names an active source at the root of its layer, if the tree has one. It also names the move: `if it belongs to this area, run spec-dna mv <from> <to>` ([types.md](types.md#a-summary-with-no-pin)). The message ends with 2 solutions. One is to make a requirement of the area active, then run `spec-dna refresh <id>`. The other is to disable the code for the project with `SD649 = "off"` under `[rules]`. A rule applies to the whole project, so no key disables SD649 for one summary. Do not delete the summary: in a layer with `keep = "forever"`, a deleted document gives SD202. SD642 and SD646 report the other cases of a summary with no pin. With an item in the frontier, the code is SD642. With a document that pins the summary, the code is SD646. SD649 reads no `system` or `product` document. Its target is empty, so a change of the reason does not make it new. It is new in 0.8.2. |

- Each stale pin is one diagnostic with the pin as its target. Thus the gate sees a second stale pin of a document as new. A stale summary of the base is not new, so it does not stop a later change.
- The message of SD641 and SD642 names the pin or the item, and the command `spec-dna refresh <id>`. A person or an agent reads the requirement, edits the text of the summary, then runs `refresh`. If the text still holds, `refresh <id> --holds` writes the pins, and SD645 shows that claim in the diff.
- The check does not read the meaning. A summary with a wrong text and current pins passes. SD645 shows a claim: it does not check it.
- With the key `rolls-up`, the message of SD642, SD643 and SD644 ends with the source layers. The fix of these 3 codes then names the new items. With no key, the messages and the fixes are the texts of 0.8.0.
- SD646 and SD647 compare with the base by the fingerprint, as SD641 does. A summary of 0.8.0 with an empty frontier that another roll-up document pins gets SD646 after the upgrade, a warning in `standard` and `strict`. SD647 needs the key `rolls-up`.
- SD646 is a warning also in `strict` ([ADR 0017](adr/0017-profiles.md)). A change can remove the last requirement of an area. The summary of the area then has no pin. The level above must still pin that summary (SD642), and a layer with `keep = "forever"` keeps its id (SD202).

  As an error, SD646 would stop `finish`, and no edit could clear it. After such a change, the warning needs no other action: keep the text of the summary true.
- SD645 uses the base of the change checks (the merge base of `--base` and `HEAD`), or `HEAD` when there is none. `refresh` uses the same base for its guard.
- `finish` runs the roll-up. It does not count SD641 and SD642 of a due document that it leaves stale ([finish](commands.md#finish)). `mv` does not count SD641 and SD642 either, and it names the summaries that the move makes stale ([mv](commands.md#mv)).

## Budgets (SD701 to SD704)

| Code | Name | Severity | Meaning |
| --- | --- | --- | --- |
| SD701 | budget-soft | warning | A document is over its soft budget. |
| SD702 | budget-hard | error | A document is over its hard budget. Against the base, it is new, it was under the hard budget, or it grew by more than `[budgets] growth` characters (default 4,000). A document whose type changed compares like a new one, unless SD205 accepts the change. The growth that [the comparison](config.md#the-comparison-with-the-base) leaves out does not count. |
| SD703 | budget-grew | warning | A document over its soft budget grew against the base. It is under its hard budget, or over it by at most `[budgets] growth` characters. |
| SD704 | budget-hard-kept | warning | A document is over its hard budget, but it was over it in the base and did not grow. Or only growth that the comparison leaves out put it over. Or a split moved it out of a document over its hard budget (its section aliases name that document). Or the change edits it and the entry `SD704 = "error"` applies. In a root with `enforce-budgets = false`, every document over its hard budget gives SD704. |

The budget of a document is the budget of its type in the head. SD701 reads the size of the head only. SD702 to SD704 compare it with the base by [the comparison](config.md#the-comparison-with-the-base): the links that `mv` rewrites are no growth, and neither is the amendment growth that `budgets.amendment-growth` allows.

SD704 is new in these cases only:

- a split moved the document out of a document over its hard budget;
- the root has `enforce-budgets = false`, and the document is new, crossed the budget or grew;
- the entry `SD704 = "error"` of `[rules]` gives the severity, and the change edits the body text of a document that was over the hard budget in the base. This finding takes the place of SD703, and of an SD702 that is not an error.

After a [type change that SD205 accepts](#a-type-change-that-sd205-accepts), the size of the base still counts. Thus a document that is over the budget of its new type, and that was as large before, gives SD704 and no SD702.

Each other change of type compares like a new document. This is so for a document that is not in force too, such as a `research` document that becomes a `rule`. It is also so when only `spec-dna.toml` changes the type: the type in the base is the type that the configuration of the base gives (see [the gate](#the-gate) for when `check` reads it). A file that this configuration reads as no document, such as a file of a new root, compares like a new document too.

## Area budgets (SD705 to SD707)

These codes are new in 0.8.0. They are in the rule group `area-budget`, so a rule for the group `budgets` does not change them. They need the table `[budgets.area]` ([config.md](config.md#area-budget)). With no table, they give nothing. They are off in `lite`.

Each finding is on the summary of the area, or on the folder of the area if it has no summary. Its target is the area, and `.` is the root area.

| Code | Name | Severity | Meaning |
| --- | --- | --- | --- |
| SD705 | area-budget-soft | warning | An area is over its soft budget, and not over its hard budget. It is new if the area was not over the soft budget in the base. |
| SD706 | area-budget-hard | error | An area is over its hard budget. Against the base, it is new, it was under the hard budget, or it grew by more than `[budgets] growth` characters. |
| SD707 | area-budget-hard-kept | warning | An area is over its hard budget, and it was over it in the base. It grew by at most `[budgets] growth` characters (new), or it did not grow (not new). |

- The size of an area is the sum of its documents that are not inactive. A summary of a sub-area counts in place of the documents of that sub-area.
- To fix SD706, split the area with `spec-dna mv` and give each sub-area a summary (`spec-dna new summary`), or condense its documents.
- The gate compares an area with the base by its folders.
- A change that adds at most `[budgets] growth` characters to an area that is over its hard budget in the base gives SD707, not SD706.

## Requirement text (SD801 to SD807)

| Code | Name | Severity | Meaning |
| --- | --- | --- | --- |
| SD801 | requirement-keyword | warning | A requirement has no uppercase BCP 14 keyword. |
| SD802 | ears-pattern | warning | An `If` requirement has no `then`. |
| SD803 | sentence-length | warning | A requirement sentence is longer than `lint.max-words`. |
| SD804 | vague-term | warning | A requirement uses a term from the vague-term list. The word "many" after "how" ("how many") is a question about a number, so it is not vague. |
| SD805 | passive-voice | warning | A requirement uses a passive construction (heuristic). |
| SD806 | requirements-unrecognized | warning | A `requirements`, `interface` or `rule` document has bare tokens that match a `legacy-keys` pattern, but no recognized requirement. Or spec-dna recognizes some requirements, but a list item or a table row starts with a `legacy-keys` token. This token is not the key of one of them. The legacy keys can be in a syntax that spec-dna does not read, such as a table. |
| SD807 | requirement-colon-missing | warning | In a `requirements`, `interface` or `rule` document, a list item starts with a bold slug key and has a BCP 14 keyword. No colon follows the key (`- **key** [1.1]: sentence`). Thus the item is not a requirement. |

The requirement lint (SD801 to SD805) is off in the `lite` and `standard` profiles. It is a warning in `strict`. The rule `lint` changes this.

The requirement lint (SD801 to SD805) and SD904 read English word lists. A `language` with a primary subtag other than `en` disables them, also with `check --lint`. SD903 does not depend on `language`.

The [research matrix](dev/matrix.md), section "Controlled-language lint", describes the lint warnings SD803 to SD805 and their sources.

## Layers (SD901 to SD904 and SD907)

These codes are new in 0.6.0. The rule group `layers` sets their severity ([profiles.md](profiles.md)). [Checks of the layers and of the requirement text](#checks-of-the-layers-and-of-the-requirement-text) gives their details.

| Code | Name | Severity | Meaning |
| --- | --- | --- | --- |
| SD901 | link-direction | warning | A document of a layer X references a document of a layer Y. X is more stable than Y (X is reachable from Y by `moves-to` edges), and Y does not list X in `linked-from`. A reference is a Markdown link to a document, `[[id]]`, `[[id#key]]`, `depends-on`, `supersedes` or (in an intent) `from` or `implements`. A document in no layer and a layer with no path to the other give no diagnostic. An unresolved target, an image, a stub and a generated index give none too. SD901 gives one diagnostic for each document and target. A link of a locked decision that gives SD611 does not give SD901. |
| SD902 | layer-limit | warning | A layer has more documents than `max-docs`, or more body characters than `max-chars`. The documents of all roots count. A stub and a generated index do not count. The diagnostic is on `spec-dna.toml`, so the rules and the profile of a root do not apply. |
| SD903 | history-in-requirements | warning | A recognized requirement of a `rule`, `requirements` or `interface` document has a calendar date, `round <n>`, `iteration <n>`, or a phrase of `[lint] history-terms`. |
| SD904 | term-forbidden | warning | A recognized requirement of a `rule`, `requirements` or `interface` document uses a forbidden synonym of a `terms` document. The check is off when `language` is not English. |
| SD907 | always-layer-empty | warning | The project has 30 documents or more, and `context` serves none of them to each target. SD907 counts them as the first tier of `context` does: each rule that is not inactive, with no `applies-to` or with the entry `**`, and each top file with the entry `**`. A document of a layer with `context = "on-request"` does not count. A stub and a generated index are no documents. The diagnostic is on `spec-dna.toml`, so the rules and the profile of a root do not apply. Off in `lite`. New in 0.10.0. |

## Changes (SD905 and SD910 to SD926)

These codes are new in 0.6.0, except SD923 to SD926, which are new in 0.7.0. They apply only to a project with a `[change]` table whose `policy` is not `none`. SD918 also needs an `[evals]` table. With `policy = "none"`, SD905, SD906 and SD910 to SD926 are off, and no rule enables them. The rule group `changes` sets their severity ([profiles.md](profiles.md)). The change lifecycle is in [change.md](guides/change.md).

| Code | Name | Severity | Meaning |
| --- | --- | --- | --- |
| SD905 | fan-out | warning | One change touches more requirement documents than `[change] max-fanout`. These are the documents of the delta of its spec. For a change with no delta line, they are the requirement documents of its diff. Off in `lite`. |
| SD906 | finished-folder-named | warning | A line of a tracked file that is no document names the folder of a change that the diff deletes. The deletion is the commit of `finish`, or a change that the branch added and deleted. Off in `lite`. New in 0.9.2. See [SD906](#checks-of-the-change-lifecycle). |
| SD910 | gate-approval-missing | error | A `spec.md` or a `plan.md` that is not a `draft` changes while no approval of the artifact before it counts. Code under the `Files` of a plan that no approval covers counts as an artifact. With `[change] approval = "base"`, only the base tree gives an approval. With `"branch"`, an approval commit of an approver in the branch also counts. The message names one of 9 reasons. `[change] gate` sets the severity: `block` is an error, `warn` is a warning, `off` disables the code. |
| SD911 | change-stale | warning | A started change had no commit for more than `stale-days` days (a key of the `intent` layer). It is a state code: `check --all` shows it, and it is never new. The exception is an error that a change of `spec-dna.toml` raised ([the gate](#the-gate)). Off in `lite`. |
| SD912 | started-limit | warning | More changes than `max-started` of the `intent` layer have an `accepted` intent. The diagnostic is on `spec-dna.toml`. It is new when the head has more started changes than the lifecycle base. Off in `lite`, an error in `strict`. |
| SD913 | outside-plan | warning | The diff touches a file that no item of `Files` matches. SD913 applies when a change of the diff has a plan, and the diff touches the folder of that change or the branch added it. A change that only its `Files` bring into the diff does not start SD913. Thus a small fix that edits a file of an open change gets no finding. The `Files` of such a change stay in the scope of the other changes of the diff. The message names a pull request: move the edit to a pull request of its own. The intent folder (with its `acceptance.toml`), the files of `.spec-dna/accepted/` and the documents that the delta names are always in scope. A file that SD503 does not count is always in scope. An adapter, a harness file, a hook file and a starter file of the evals are such files. So is a file whose name starts with `spec-dna`. A copy in `.agents/skills/` is also such a file when the head or the lifecycle base sets `agents-skills = true`. A path that a glob of [`[change] shared-paths`](config.md#the-table-change) matches is in scope too. So is a roll-up document ([Roll-up](#roll-up-sd641-to-sd649)), because a change can make a summary due at `finish`. Before a plan exists, SD913 gives nothing. Known limit: a path that another open change lists in its own `Files` hides SD913 for that path in this change. The reason is that SD913 asks whether any plan of the diff matches the path. No check reports it. Off in `lite`. |
| SD914 | delta-invalid | error | A delta line has an invalid form or names an absent target. Or it targets a layer that `moves-to` does not allow, or it has a hash that does not match the requirement. SD914 also reports an `Interfaces` item with one of these problems. The item is not `CHANGE <interface id>: <text>`, `ADD <interface id>: <text>` or `none`. It names an absent interface document. It has the place of another type. It names an interface that the diff does not change. SD914 is a warning for a spec that the diff does not touch, and with no lifecycle base. |
| SD915 | finish-incomplete | error | The diff deletes an intent folder whose base status is not `closed`, and the change is not finished. The head does not have the result of its delta, or an `accepted` change has an open task. See [SD915](#checks-of-the-change-lifecycle). |
| SD916 | delta-evidence-missing | error | An `ADD` or `CHANGE` requirement has no full `covers:` tag and no `verified-by` when `finish` runs, or when the diff deletes the intent folder. For a change with no delta, the same applies to each requirement whose hash differs from the base. |
| SD917 | class-too-low | warning | The `class` of an intent is lower than the proposal of the class floor. The floor reads the rows `layer-delta`, `layer-diff` and `path`, and the rows `watch` and `size` when the configuration has `watch-paths` or `large-change` ([classify](commands.md#classify)). Off in `lite`, an error in `strict`. |
| SD918 | incident-eval-missing | warning | The diff adds a document of type `incident`, and adds or changes no `*.json` file directly in `[evals] dir`. It needs `[evals]` and a `[change] policy` other than `none`. Off in `lite`. A move of an incident is not an add. |
| SD919 | concern-open | error | A spec with the status `approved` has an open concern (`- [ ]` in `Concerns`). |
| SD920 | decision-needed-unaccepted | error | A decision that `Decisions` of an `approved` spec names does not exist. Also, when `finish` runs or the diff deletes the intent folder, a decision that `Decisions` names is absent or is not `accepted`. |
| SD921 | truth-changed-without-change | warning | A requirement changed, was added or was removed, and no file under the folder of the `intent` layer changed. The requirement is in a `rule`, `requirements` or `interface` document of a `forever` layer. SD921 runs on the lifecycle base, and only with a `[change] policy` other than `none`. A plan that covers the document gives an exemption. Off in `lite`, an error in `strict`. |
| SD922 | question-open | error | A spec with the status `approved` has an open question (`- [ ]` in `Open questions`). |
| SD923 | task-incomplete | warning | A task of an `approved` plan has no `Files:` or no `Verify:`. Or its `Files:` has a glob or a folder, or its `Skip:` has no reason. A glob has `*` or `?`. A `draft` plan is not checked. A plan that a commit added when `spec-dna.toml` pinned a version before 0.7.0 is skipped. Off in `lite`, an error in `strict`. |
| SD924 | task-too-large | warning | A task of an `approved` plan lists more paths in `Files:` than `[change] max-task-files` (default 3). A plan that a commit added when `spec-dna.toml` pinned a version before 0.7.0 is skipped. Off in `lite`, an error in `strict`. |
| SD925 | checkbox-missing | warning | An item of `Concerns` or `Open questions` of a spec has no task box, so SD919 and SD922 cannot see if it is open. A spec of each status gives it, except the spec of a `closed` change. Off in `lite`, an error in `strict`. |
| SD926 | approver-agent | warning | An item of `[change] approvers` is the address of an agent or a bot. Thus a commit of this author can come from an agent, and it proves no approval of a person. The addresses are `noreply@anthropic.com` and each address that ends with `[bot]@users.noreply.github.com`. The diagnostic is on the line of the key `approvers` in `spec-dna.toml`, and the target is the item. One diagnostic for each item, with `approval = "branch"` and with `"base"`. A warning in each profile. A project that wants an agent identity as an approver sets `[rules] SD926 = "off"`. |

## An approved artifact that changed (SD943)

SD943 is new in 0.10.3 ([ADR 0057](adr/0057-an-approved-artifact-does-not-change-in-silence.md)). It reports an `intent.md` with the status `accepted`, or a `spec.md` or a `plan.md` with the status `approved`, that the diff adds or changes, when its body differs from the approved text. In 0.10.2, SD910 read the `status` line and the paths of `Files` only, so a line added to an approved body gave no diagnostic, and `finish` could apply a delta that the approver never saw.

SD943 is in no rule group. It is an error in `standard` and `strict`, and a warning in `lite`: it was a warning in every profile in 0.10.3 and 0.10.4, and became an error in 0.11.0 ([ADR 0058](adr/0058-sd943-is-an-error-and-its-message-is-exact.md), [ADR 0003](adr/0003-distribution.md), amendment of 2026-12-27). A rule `SD943 = "warning"` or `"off"` in `[rules]` sets it as for each code. It needs a `[change]` table with a `policy` other than `none`, and a lifecycle base, as SD910 does. A branch in flight that edited an approved body gets the error on upgrade. Set the artifact to `draft` and approve it again, or put the text back. For a task field that the project writes while it works, list the label in [`[change] free-task-fields`](config.md#the-table-change): it frees the field only when the base tree lists it too. A branch in flight takes the key in when it merges a base that has the key.

- The approved text:
  - With `approval = "branch"` and a walk of the branch that runs: the text at the newest approval commit of the branch. A later approval commit therefore covers each edit before it. If the walk stops because of a shallow clone, the base tree is the approved text, as with `approval = "base"`. If a merge commit of another branch stops it (SD910 reason 6), SD943 reads the first-parent line of the branch: the tip of the branch (on the test merge of a code host, the second parent of `HEAD`), its first parent, and so on. The newest approval commit of that line is the approved text. The status of an artifact at a merge commit of the line is the status of its file there, so a merge that brings `draft` makes the next approval commit of the line the approved text. An approval commit that only the merged branch brings does not count. So a status that only the merged branch approved has no approved text. And if a merged branch approves a spec again after the line approved it, the older approval commit of the line stays the approved text, and SD943 reports the merged text.
  - Else, and when the branch changed no status: the text in the base tree, if the base tree holds the same status.
  - A draft, a status that no approval commit set and that the base tree does not hold, and a change that the branch added and finished have no approved text, so they get no SD943. A status that no approval commit set, with the same status in the base tree, leaves the base tree as the approved text.
- The body is everything that a command reads from the file, wherever it stands: the file without its front matter, with the `class` of the front matter (the gate reads it). A change of `areas` or of another field is no edit of the body. 2 texts are the same when the lines are the same and the items that a command reads are the same. The lines may differ in line ends, in the spaces at the end of a line, in blank lines, in the spaces and the line breaks inside a task, and in the destination and the title of a link. A blank line inside an item of a section that a command reads, but not of a task, splits it in paragraphs, and that is a change. A blank line or a line break that changes what the parser reads is a change: it can end an HTML block, or join a label to a task.
- A command reads each list item of the sections `Delta`, `Interfaces`, `Decisions`, `Concerns`, `Files`, `Follow-ups`, `Order`, `Open questions` and `Invariants`, and the heading that names such a section (ATX, setext, with marks such as bold). `Invariants` is a section at level 2 only. A command reads them under a `###` heading, in a quote, and inside `## Deviations` and `## Lessons`. SD943 compares each of these lines. The items of `## Deviations` are free. A line that no command reads is not applied by `finish`.
- These edits are free, and they give no SD943:

  | Edit | Reason |
  | --- | --- |
  | The task box of an item of `Order` | The plan is a to-do list. |
  | A `Skip:` label of a task, with its text | A task closes with `Skip:` in place of a tick. |
  | An `Actual:` label of a task, with its text | The builder writes the real hours after the work. |
  | The prose and the items of `## Deviations` and of `## Lessons` | The builder writes the differences between the plan and the work, and what the change taught. |
  | The destination of a link | `spec-dna mv` rewrites the links to a document that it moves. |
  | A field of `[change] free-task-fields`, with its text | The project writes the field while it works, such as `State:`. |

  A free section ends at the next heading of level 1 or 2, in each form that the parser reads as a heading, and a fence or a comment hides a heading as it does elsewhere. A list that a command reads stays compared inside it. A deviation that changes a delta line is not free: the line is a delta line, and SD943 reports it.
- A label of `free-task-fields` starts a free field when it follows white space or the start of the task and is not in a code span. The match is exact and case-sensitive, as for `Actual:`. The field ends at the next label of a task (`Files:`, `Verify:`, `Hours:`, `Actual:`, `Skip:`, `By:`), at the next label of the list, or at the end of the task. A label counts only if the base tree lists it too, so a branch cannot free its own edit with a change of `spec-dna.toml`: a branch that adds the key gets SD943 for the first edit of the field, and the key must merge first.
- The message names the artifact, the place of the approved text (the approval commit or the base tree), the first change, the count of the lines that differ (a line that the head replaces counts once), and the way out.
  - The line of the finding is the line of the head file, from 1, as an editor shows it, with the front matter counted. For a task, it is the line inside the task where the text first differs, also when it is not the first line of the task. A line that the head adds gives the new line. A line that the head loses gives the line that stands in its place, or the last line of the body if the head lost lines at its end. A task that lost its last lines gives the last line of the task. A blank line is no part of the body: a line that the head loses gives the next line of the body, not a blank line, and a change of only blank lines gives no finding, with 3 exceptions: a blank line that splits or joins an item of a section that a command reads gives the first line of that item; a blank line that is removed so that the next line joins a task gives that line; a blank line that is added so that a line leaves a task gives the last line of the task. A blank line inside a task gives no finding. The heading of a section `Deviations` or `Lessons` is no part of the body either, so a lost line just before such a section gives the next line of the body after that section. If the lines are the same and only the items that a command reads differ, the line is the first line of the first such item.
  - The first change for a line that changed is the part of the head line that differs from the approved line, with 40 characters before it and 40 characters after it, cut at a character, and `...` where the line is cut. A line that is shorter than that is shown whole. A differing part of more than 200 characters is cut after 200 characters. A block of lines that the head adds shows the first added line, up to 200 characters. A block of lines that the head loses, with the rest of the body the same, shows the first lost approved line after `(a line of the approved text is gone)`. A line that the head loses inside a task, or at its end, has no such mark: the message shows the part of the form of the task that differs. A task is compared as one line of the form of the task, so for a task the text can hold the earlier lines of the task before the change.
- The way out: set the artifact to `draft` in a commit, then approve it again with an approval commit. The new approval commit gives the new approved text. Or put the text back. With `approval = "base"` (the only mode of `strict`) the branch has no approval commit that counts: set the artifact to `draft` in a pull request, merge it, and approve it again in a later pull request.
- `finish` has a rule for the delta of the spec. If the delta is the same as in the base tree, or the base tree has no such change, it stops, in every profile, when the text of a delta line differs from the delta at the newest approval commit in `base..HEAD`, the newest commit there that sets the status `approved` on `spec.md`, if its change to `spec.md` is the `status` line and nothing else ([finish](commands.md#finish), step 3).
- A merge commit of another branch stops SD910 (reason 6), and it does not stop SD943. A shallow clone stops both: SD943 then reads the base tree only, so it can stay silent on an artifact that the branch approved. SD910 reports the stop. An artifact that no approval commit of an approver approved (reasons 2, 3 and 4), and a change that the branch finished (reason 7), have no approved text and get no SD943.
- A squash merge puts the approval commits out of the history. After it, SD943 reads the base tree only, and `finish` compares with the base tree, as in 0.10.2.
- Limits of the free edits: a box of each section but `Order`, a nested box, and a `Skip:` or `Actual:` label that stands before a later paragraph or code block of its task are text, and they give SD943. The title of a link, as in `[a](b "title")`, is cut with its destination: a changed title or destination gives no finding (if it holds no task label), and `finish` writes it after the merge, as in 0.10.2 (for a change that the base has, `finish` stops at it). A `Skip:` or `Actual:` label on a box item with no task id is text. A paragraph under a `### Files` heading inside a free section is read for hints only (`next`, `status`, and the messages of SD913 and SD915), and SD943 does not compare it. A `spec-dna mv` of a document that a delta links to can stop `finish` with SD914, as in 0.10.2. A task whose whole text is `x` gives a false finding when its box is ticked. If the head file has a link definition whose destination or title goes over more than 1 line, outside a task and outside the sections `Deviations` and `Lessons`, the line of each finding in that file is 1, also for an edit before or after the definition, as in 0.10.4. The exception is a finding where only what a command reads differs: it keeps the line of its first item. If an `Actual:`, `Skip:` or listed label is added and its field runs over a later line before the next label of the task (a continuation line, a later paragraph or a code block), the label is text, and the message names the last line of the task, not the edited line (0.10.4 names the first line of the task for `Actual:` and `Skip:`). If the next line starts with a label such as `Files:`, the field ends there, and SD943 gives nothing. If an edit removes or renames the label that ends an `Actual:`, `Skip:` or listed field (the label of the next line), and that line is not the last line of the task, the message names the line after the edited one (0.10.4 names the first line of the task). When a line is lost and a later line also changes, the message shows the line that took the place of the lost line, with no mark that it is not the changed line, as in 0.10.4: the line number is that line. A file that is not UTF-8 is compared with its bad bytes replaced.
- A sequence of an approval commit, `draft`, and then `approved` with more changes of `spec.md` leaves `finish` with no approval commit to compare with, as in 0.10.2. A file that a commit deletes and a later commit adds again as `approved` has no approval commit for `finish` either.

## The acceptance record (SD927 to SD935)

These codes are new in 0.8.0. They are in the rule group `acceptance`, so a rule for the group `changes` does not change them. In `lite`, each of them is off. A rule for the group `acceptance`, or for one code, turns them on there.

With `[change] policy = "none"` they are off, and no rule enables them. The severity of each code is an error in `standard` and `strict`. [The acceptance record](config.md#the-acceptance-record) describes the key, and [accept](commands.md#accept) describes the command and the record.

| Code | Name | Severity | Meaning |
| --- | --- | --- | --- |
| SD927 | acceptance-missing | error | A change that needs a record (see the rule below) has none. This is so when the diff deletes its folder and the diff adds no archive file of the change. A record in the folder of the base does not count. It is also so when `finish` finds no `acceptance.toml` in the folder. In a shallow clone, the commit that added the plan can be absent. Thus the message names the clone: fetch the full history (`fetch-depth: 0`) |
| SD928 | acceptance-invalid | error | The record breaks a rule of a valid record. SD928 checks the format, the change name, the scope and the paths. An entry of `paths` is a pattern of the scope, so `scope` does not need to match it. An empty `scope` breaks a rule only when `paths` is empty too and the plan has a path in `Files` ([ADR 0054](adr/0054-a-record-for-a-large-change.md)). `paths` holds code paths only, or document paths only. A record with both gives the message ``"`paths` mixes code paths and document paths: `<code path>` and `<document path>`"``. A record of 0.8.2 with `paths = []` and `Files: none` in each task stays valid. SD928 also checks a `[[proof]]` entry: its `state`, and either `cases` (the names, the form of 0.10.4) or `count` (an integer, not negative) and `hash` (16 hexadecimal digits), never both. It also checks a value `pending`, an acceptor field, the number of an acceptor in an attempt or a finding, and a missing reason. It checks the result logic: an `accepted` result with a `blocker` finding, or a `rejected` result with no reason. A note never gives `rejected`. It checks a finding with a severity other than `blocker` or `note`, and an entry `[[acceptor]]` with no valid `roles`. The rules of a `[[follow-up]]` entry cover the shape, the notes that `closes` names, the tree of each link and the diff of the fix. They also cover the budget of 16384 bytes for the whole chain, and the `brief` of the follow-up. For a base entry, they also cover the `kind`, the key `carried` and the rules C1 to C4. The limit is 3 base entries ([accept](commands.md#accept) gives them). An id that 2 `[[invariant]]` entries or 2 `[[deviation]]` entries share also breaks a rule (the message names the id). A `rejected` record that a later commit of its life sets to `accepted` also breaks a rule. The message says that the record said `rejected` at a commit, and that a later edit cannot accept it. This rule reads the history of a record in a folder, not of an archive file. A record of format 1 in the folder of a change also breaks a rule. The message says that format 1 is the format of the pre-release of 0.8.0. It also says to delete the record, commit, and accept again. A record in the folder of a change over `[change] max-record-bytes` (default 16,384 bytes) also breaks a rule, and the message names the key. Each record has at most 65,536 bytes. The tool reads an archive file of format 1, and no rule of format 2 applies to it. SD928 also reports an entry whose `brief` is not the brief of the commit that added the entry. The message says to remove the entry and accept again from a new brief. A shallow clone that cuts the commits of the branch gives SD928 with the fix `fetch-depth: 0` |
| SD929 | acceptance-stale | error | The record is stale in each of these cases. First, the `scope` of the record is not the scope of the plan of the head. This is a pattern of `Files` that the plan has and the record has not, or the reverse. Both sides leave out the globs of `[change] shared-paths`, so a change of that key after the acceptance does not make a record stale. Both sides also leave out each entry of `paths`, so a record that holds such an entry in `scope` (0.10.0 and before) and a record that does not (0.10.1) give the same result. An entry of `paths` that no pattern of the plan and no glob of `shared-paths` covers goes into the message of the reverse case: the plan dropped it. A glob that a later commit removes from the key reads as a pattern that the plan lacks, and the message names `shared-paths`. Second, a changed code path is covered only by a glob of `[change] shared-paths` that the base configuration has not. This occurs when the key changed after the acceptance: accept again, or revert. Third, a changed code path is in `Files` only as a bare name or a path with a space. Also, neither `scope`, `paths` nor `shared-paths` covers it. A record cannot hold such a pattern. Write `./Makefile` or a glob. Fourth, the hash of `paths` differs from the tree of the last link of the chain. This is the `tree` of the last follow-up, else the `tree` of the record. The fourth case also needs this: the rule of [merged work](#the-record-of-merged-work) does not apply to each path that differs. Fifth, the diff has a code path that `scope` matches and `paths` does not list. The hash reads the entry of each listed path, a document path too. Thus an edit of a listed document after the acceptance makes the record stale. This is also true for an edit that a base commit brings into the test merge. The rule of [merged work](#the-record-of-merged-work) is the one exception. The message of the hash says "the code that `paths` lists", also for documents. The fifth case is for code paths only. A code path that the diff gets after a record of documents makes it stale. A document that `paths` does not list makes no record stale. One function decides it for `accept`, `next`, `finish` and `check`. A plan edit that adds or drops a `Files` path after the acceptance makes the record stale. The fix for an archive file, after `finish`, has these steps. Run `git revert --no-commit` on the commit of `finish`, and delete `<folder>/acceptance.toml`. Commit, merge the base, accept again, and run `finish` again. The revert commit then holds no record, so it gives no SD932. For a record in the folder, before `finish` (`next`, `finish --dry-run`), run `spec-dna next <slug>`. It names a base follow-up when the record allows one. Otherwise, delete the record, accept again, and run `finish` again. The message of a cause of the base also starts its fix with ``run `spec-dna next <slug>` `` ([the record of merged work](#the-record-of-merged-work)). The fix text of the finding follows the place that its message names |
| SD930 | acceptance-rejected | error | The top `result` of the record is `rejected`. A record says `rejected` only for a reason. The reason is a `blocker` finding, a `violated` invariant, a `rejected` deviation or a `rejected` follow-up (SD928 reports a `rejected` result with no reason) |
| SD931 | self-accepted | error | 2 acceptor entries have the same `session` and the same `agent`. The value `unknown` matches no value, and `accept` writes `agent = "unknown"`. Thus the code reports only a value that a person or an agent writes by hand. It cannot detect a forger |
| SD932 | record-commit-invalid | error | A commit of the current life of the record adds or edits the record and also changes another path. Or an entry of `acknowledged-by` does not count. SD932 applies with `[change] approval = "branch"` only. A life of the record is the unbroken run of commits that hold it. A commit that deletes the record, with no move to the archive, ends the life. Thus SD932 reads no commit of an earlier life. The fix for a mixed commit is to delete the record in a commit of its own, then to accept again. You do not need a rewrite of the history. A commit that moves the record to the archive (`finish`) and the revert of that commit continue the life. [The acknowledgement](#the-acknowledgement-with-branch) gives the conditions of an entry that counts, and the carry of a base follow-up. A commit that only adds or fills a base follow-up keeps the counted entries. A `carried` that lists an e-mail that did not count gives a message of its own. A shallow clone, or a merge commit that merges another branch, stops the walk, and the message names the cause. In a shallow clone, fetch the full history (`fetch-depth: 0`). With `base`, spec-dna does not use SD932, because nothing in CI checks that a record commit is alone |
| SD933 | acceptor-missing | error | The record has fewer acceptor entries than the change needs: 1 for a `routine` change, `[change] higher-risk-acceptors` for a `higher-risk` change. The class is the class for the acceptance, and the value is the larger of the head and the base. Each role of [`[owners]`](config.md#the-table-owners) that matches a role path of the change also needs an entry that names it in `roles`. One entry can name more than one role, and it also counts in the number of acceptors. The message names each role that no entry has |
| SD934 | ack-missing | error | The record has a deviation, and no entry of `acknowledged-by` of an approver counts. SD934 applies with `[change] approval = "branch"` only. The message names the approvers. An entry that a base follow-up carried counts ([the acknowledgement](#the-acknowledgement-with-branch)). An approver runs `spec-dna approve <slug> acceptance` in a terminal of their own. SD934 runs in `finish` (part 5.3 of step 5: a stop prints `step 5`), and on the archive file where the diff deletes the folder. With `base`, and so in `strict`, spec-dna does not use SD934, because the merge acknowledges a deviation |
| SD941 | acceptance-rerun | error | The record of the head comes after 2 rejected records of the change. Also, no approval commit of `plan.md` by an approver comes after the second. SD941 applies with `[change] approval = "branch"`. The owner gives permission with a new approval of the plan. Commit `status: draft` of `plan.md` on its own. Then the approver runs `spec-dna approve <slug> plan`. The hook `check --staged` refuses the draft commit with SD401, and the later checks give SD910 reason 9 until the approval commit. Skip the commit hook for the draft commit only, and name the skip in the body of the commit. After the approval commit, both codes are gone, and the count starts again at 0. The code runs where the diff adds or changes a record, so the hook `check --staged` stops the commit of a third record. It also runs where the diff deletes the folder, and in `finish` step 5.2. A shallow clone that cuts the branch gives SD941 with the fix `fetch-depth: 0`. spec-dna does not use SD941 with `base`, and so not in `strict`. The reason is that no file of a branch holds a statement of the owner that an agent cannot write. Thus `next` stops the agent and the merge decides |
| SD935 | record-edited | error | The diff changes or deletes a file of `.spec-dna/accepted/`. The folder is the archive of the records of finished changes. The code also reports a file that the diff adds and that is not the record that `finish` moves. Take an added archive file of a change that needs a record. Its content must be the content of its folder record (line ends CRLF and LF count the same). The folder record is the newest text of `<folder>/acceptance.toml` in the commits of the branch, else its text in the base. If the content differs, or no such text exists, SD935 reports the archive file. The rule covers a later commit that edits an archive file that the branch added, because the diff holds the last content only. An added archive file of another change, with no need for a record, is no finding. Only a path of `.spec-dna/accepted/` is an archive file. A commit can move the archive file out of the folder (for example to `notes/<slug>.toml`). Then SD927 reports the missing archive file, and SD935 reports the path where the record of the change now is. A file elsewhere that does not read as the record of the change is no archive file |

A change needs a record when the acceptance is on (SD927 is not off), its plan is new, and `[change] acceptance-for` asks for it. A closed change needs none, and a small fix has no plan. One rule serves `finish`, `check` and `next`:

- `acceptance-for` is `all`, or it is `higher-risk` and the class of the change for the acceptance is `higher-risk`. The profile gives the default: `all` in `strict`, and `higher-risk` in `standard` and `lite`. A routine change in `standard` thus needs no record, and `next` names the review of 0.7.1. [The configuration](config.md#the-acceptance-record) gives the class and the rule of the stricter value of the head and the base. SD620 (`reliable-for`) reads the same class.

- A plan that the lifecycle base does not have is new: a commit of the branch added it, or no commit did. Thus a branch cannot set the pin back for one commit to skip the record.
- A plan that the base has is new in one case. In this case, the newest commit that added it, and that is an ancestor of the base, pinned 0.8.0 or later in `spec-dna.toml`. A pin before 0.8.0 needs no record, and `next` and `finish` print the note ``note: `<plan>` was added when spec-dna.toml pinned <pin>, before 0.8.0, so the change needs no acceptance record; to opt in, start one agent `acceptor` with the prompt `cd '<root>' && spec-dna accept <slug> --brief`: its record ends the exemption`` (`finish` on stderr).

  A record in the folder of the change ends the exemption: step 5.2 of `finish` then checks the record as for a plan of 0.8.0. A shallow clone has no such commit, and a commit with no pin gives no version. Both need a record, as the stricter result.
- After `upgrade` alone, a repository of 0.7.1 gets no new diagnostic. The codes run only in `finish` and where a diff touches a record, an archive file or a deleted folder.

### The acknowledgement with `branch`

A record that has a deviation needs an acknowledgement before `finish`. With `approval = "base"`, the merge of the pull request acknowledges it, and spec-dna does not use SD932 or SD934. With `approval = "branch"`, the command `spec-dna approve <slug> acceptance` ([commands.md](commands.md#approve)) adds the e-mail of its author to `acknowledged-by` and commits the record alone. The command refuses an author outside `[change] approvers`, as for each artifact. SD934 needs the entry of an approver that counts. SD932 and SD934 read `approval` as the stricter of the head and the base tree.

The walk reads the commits of the record in the folder, from the base to `HEAD`. With `check --staged`, it also reads the staged changes. It starts with the entries of the record in the base tree, because their own pull request walked them. An entry counts when all these conditions hold:

- An approval commit (`spec-dna approve <slug> acceptance`) added the entry.
- The author of that commit has the e-mail of the entry.
- The commit changes the `acknowledged-by` line alone.
- No later commit changes the record. The exception is a commit that the carry keeps (below).

SD932 reports each entry of the record that does not count. It also reports each commit that changes the record and another path. A note follow-up commit that keeps an entry, or a commit that adds an entry for another author, gives SD932.

Any other change of the record clears each counted entry. Thus no entry stays after a change of the text that it acknowledged. The approver then runs `approve` again. The carry of a base follow-up is the one change that keeps the entries.

**The carry of a base follow-up** (rule W). A base follow-up changes no deviation, no verdict and no finding. Thus the approver needs no new text to read. A commit, or the staged changes of `check --staged`, that is no approval commit keeps the counted entries when all these conditions are true. Else it clears them, as in 0.9.1.

- W1. The commit changes the record alone, and it is no merge commit.
- W2. The record reads before and after the commit.
- W3. `acknowledged-by` has the same entries before and after. The compare ignores case and order.
- W4. The text before the first line `[[follow-up]]` is the same, byte for byte, before and after the commit. The one exception is the blank line that `accept --follow-up` writes after a record that had no entry. Thus no deviation, verdict, answer, finding, attempt, acceptor or top `result` changes. A comment, a space or a changed layout there clears the entries too.

  A table other than `[[follow-up]]` after the first entry clears the entries. The 2 records, read as values, must also be equal when you remove the `[[follow-up]]` entries and `acknowledged-by`.
- W5. The entries of `[[follow-up]]` obey these rules:
  - The entries before the commit are the first entries after it, and each one before the last is the same byte for byte.
  - The last entry before can change only in `brief`, `session`, `agent`, `result` and `text`, and only where its line was `<key> = "pending"`. This is the case where the agent fills an entry that a commit holds.
  - The filled value is on one line, and no line is added or taken out.
  - At most one entry is new. The text of a new entry is free (a comment in it is allowed), because the approver did not acknowledge it.
  - Each entry that is new or that changed has `kind = "base"`.
  - A commit that adds or fills no entry keeps nothing.
- W6. `carried` of each such entry lists the counted entries, no more and no fewer. The compare ignores case and order. The walk computes the list again, so a written value gains nothing.

After a carry, the entries count, so SD934 gives no finding. `carried` names the entries that the follow-up carried. A later commit that clears an entry also takes it out of the carry. With `approval = "branch"`, step 5.3 of `finish` prints one more line for each carry ([finish](commands.md#finish)). A note follow-up carries nothing. A new or changed deviation needs a new acknowledgement (W4), and a new record starts a new life with no carry.

If W1 to W5 are true and `carried` lists an e-mail that did not count, SD932 gives the message ``follow-up <n> lists `<e-mail>` in `carried`, and no acknowledgement of `<e-mail>` counted before its commit <12 characters>; remove the entry, and run the follow-up again``. For `check --staged`, the words after `before` are `the staged changes`. The commit also clears the counted entries, so each entry gives its message of 0.9.1 too. A later commit of the record removes the finding. A missing `carried`, or a list with fewer entries than counted, gives the message of 0.9.1 only.

An agent cannot add an entry: only the approval commit of its author adds one. It cannot carry an entry that did not count (W6), and it cannot change a deviation and keep an entry (W4). A base follow-up that breaks a rule of SD928 can keep an entry for SD932, but SD928 stops `finish` and `check`.

A commit of a second approver keeps the first entry, because it only adds an entry. The commit of `finish` deletes the folder and adds the archive file with the same bytes, so it keeps the counted entries. Any other commit that deletes the record clears the entries. SD932 does not read a deletion as an edit, so a record that a later commit writes again starts with no entry.

When the entries of an old text are stale, `approve` first removes them in a commit of its own. It then adds the author in the approval commit. A record that `accept` extends with a second acceptor or a note follow-up gets `acknowledged-by = []`, so the approver acknowledges the new text. A base follow-up keeps the list.

### The record of merged work

Work can merge into the base before a branch accepts the change. A later base commit leaves the record fresh when it only adds lines to a listed file and brings back no removed line ([ADR 0032, amendment of 2026-12-08](adr/0032-acceptance-in-one-pass.md#2026-12-08-the-record-of-merged-work)).

The rule helps only when the base added lines to a listed file. A base commit that changes or removes any line of that file, also a line far from the work, makes the record stale. A file that many changes edit often gets such a commit, so this rule can give no help there.

A stale record of this kind needs a base follow-up, not a full run, while the limits hold. `next` names the follow-up. It is a short check of the base diff by an agent, with the commands of the tie. It keeps the acknowledgement of an approver ([accept](commands.md#accept), [the carry](#the-acknowledgement-with-branch)).

A full run is still due when `accept --follow-up` refuses for one of these causes:

- another cause of the staleness
- an edit of the branch to a listed path
- a rebase
- a binary file
- more than 3 base follow-ups
- more than 16384 bytes of diff in the chain

[What a base follow-up does not prove](#what-a-base-follow-up-does-not-prove) lists what the short check leaves out.

The rule runs only when the hash of `paths` is not the `tree` of the last link. "The base" is the lifecycle base.

- A is the commit that added the plan. When the tree of the base has `plan.md`, A is the newest commit of the first-parent line of the base that adds it. Thus a branch cannot move A. Else A is the newest commit of `HEAD` that adds it. A shallow clone has no A.

  Steps 2 and 4 of `paths` of [accept](commands.md#accept) use A too. So do the roles of `[owners]` since the plan, and the walk of [next](commands.md#next) for merged work.
- E is the merge of the work. It is the newest commit of that line, from A, with this property. Its diff against its first parent changes a path of `Files` outside the folder of the change. The diff also changes a path in that folder.
- R: among the first-parent commits of the branch, the oldest commit of the newest unbroken run whose folder record has the last `tree`. The hash of `paths` in R must be that `tree`. If the record of the base has that `tree`, there is no R.
- M: the merge base of R and the base.

Each listed path that differs from R makes the record stale, unless all 4 conditions are true:

1. The tree of the base has the plan. A and E exist, and each is M or an ancestor of M.
2. The diff of the branch against the base does not have the path. The path has the same entry at R and at M.
3. The path is a text file at R and now (no NUL byte), with the mode 100644 or 100755, the same at both.
4. The base only added lines to the path, and no line text that the work made rarer came back.

Condition 4 reads no diff, because a diff can place a change at any of several equal lines. It reads the file as a list of lines in 4 versions. These are the versions at the first parent of A, at E, at R and in the tree that the check reads. A version with no file, or an A with no parent, gives an empty list.

A line ends at a line feed, so a carriage return is a part of its text. A last line with no line feed is equal to the same line with one. Both of these must be true:

- Each line of the file at R is in the checked file, in the same order.
- No line text that left the file before the record occurs more often in the checked file than at R. A text left the file if it occurs more often before A than at E, or more often at E than at R.

A path is also stale if git cannot read one of these versions, as in a partial clone: the check fetches nothing. 1 `git cat-file --batch` process reads the versions of all paths.

The cause in the message depends on who changed the path:

- No path that differs is in the diff of the branch, and each one has another entry at the base than at M. The message is ``the base changed `<path>` after the acceptance (<commit>, <commit>): <reason>``. The commits are those of `R..HEAD`, with no merge commit, that change a stale path. The message names at most 4, then `and <n> more`.

  Each other stale path follows as ``; also `<path>`: <reason>``. The reason is "the base removed or changed a line of the file" or "the base brought back a removed line". Or the reason says why the path gets no relief.
- There is no R because the record of the base has the `tree`, and no listed path is in the diff of the branch: `no commit of the branch holds the tree of the record (the base holds the record already: it merged with the work, and a base follow-up needs the record on the branch)`.
- There is no R for another cause, and no listed path is in the diff of the branch: `no commit of the branch holds the tree of the record (for example after a rebase): merge the base, do not rebase`.
- Else the message names the hash, as in 0.9.0, also when the branch changed a path and then restored the text of the base. `next` then offers the follow-up of an open note, as in 0.9.0.

  A path that differs from R can be in the diff of the branch, and the base can change it after M. Then the message adds ``; the base and the branch both changed `<path>` ``. In this case, 2 other texts also say that a full acceptance is due. These are a refusal of the note follow-up for its open notes, and an item of `next` that asks for a full run. With 2 or more merge bases of R and the base, the message adds no path. The reason is that git reads 1 of them, so the fact is not certain.

`finish`, `check` where the diff deletes the folder, and `next` also read the local tip of the base. This is `--base` as given, else `origin/HEAD`, else the branch of `[change] base`. They fetch nothing. They print 1 note when all these are true:

- The tip is not the lifecycle base.
- The tip changes a listed path.
- The rule makes the record stale in the test merge with that tip.

The note is ``the base `<ref>` (local tip <12 characters>, no fetch) changes `<path>` after the merge base, and the test merge makes the record of `<slug>` stale; fetch first, then merge the base, then run `spec-dna next <slug>` ``. The note reads the local ref only, so the tip can be old: fetch before you act on it.

The record can be merged with the work while the branch changes no listed path. Then the note ends with `fetch first; the record merged with the work, so a full acceptance is due after the merge of the base` in place of the last 3 steps. In `check`, where `finish` deleted the folder, the note ends with `fetch first; the fix of SD929 applies after the merge of the base` in place of them. The note changes no diagnostic and no exit code.

Limits:

- The rule proves 2 facts. Each line of the file at R is there, in order. No line text that the work made rarer came back. An added line can change what the others mean: it can sit between the lines of the work, override one or make one dead. A removed line can return where the work only moved it or renamed its file. It can also return where another commit added the same text between the plan and the work.
- A change or a removal of any line of a listed file makes the record stale, also far from the work. A base follow-up then checks the edit.
- Condition 4 compares texts only. Thus an added empty line or `}` makes the record stale if such a line left the file before the record.
- A rebase, and a record that the base holds already, get no relief. For a rebase, the advice is to merge the base and not to rebase. For a record that the base holds already, a merge of the base cannot help: accept again.
- `accept` does not use this rule: a new entry binds the tree that it reads ([accept](commands.md#accept)).

### What a base follow-up does not prove

A base follow-up checks less than a full acceptance. Its agent reads the base diff, and the tool checks that only base commits changed the paths of the fix. A base follow-up does not prove these facts:

- That an agent read each listed file whole in the tree that `finish` merges. The first acceptor read the work. A base follow-up reads only the diff of the base and the context of the diff.
- That the whole `Proof` passed on the tree now. Only the commands of the tie run, or none where the plan cannot tell ([accept](commands.md#accept) gives the tie). The table `[[proof]]` stays a snapshot of the first record.
- That a line that the base did not change still means the same. A hunk can change the meaning of a line far from it, also in a file that `paths` does not list.
- That the base diff keeps each invariant, with `[change] invariants` off (the default): the brief then holds no invariant, also when the spec has the section.
- That a person read the base diff. The acknowledgement is of the text of the record. An agent checked the deviations of the plan against the base diff, because the brief lists only these. A deviation that is in the record and not in the plan is not in the brief.
- That 2 base edits together keep a requirement true when each edit keeps it alone. The limit of 3 base follow-ups in a chain, and the budget of 16384 bytes for the diff of the chain, reduce this risk. The number 3 is a judgment, not a measurement.

### The stop rule

A change has at most 2 full runs before the owner decides (the stop rule). The count reads the commits of the branch. The life of a record is an unbroken run of commits that hold `<folder>/acceptance.toml`. A commit with no such file ends the life, and the next record starts a new one.

A life counts as one rejected record when the record says `rejected` at one or more of its commits. Thus an edit of the findings, the second entry of one round in `strict` and a follow-up start nothing new. A base follow-up adds a link, not a life, so it is no run. If it says `rejected`, the record says `rejected` (SD930), and the life counts as one rejected record. This holds also when the base, and not the branch, broke the work.

The full run that follows is a new life. A record that the tree of the base holds starts a life that counts once. The count stays after the deletion of a record, because the commits keep it. In one life, a record that said `rejected` cannot say `accepted` later (SD928). Fix the code, delete the record, commit, and accept again.

The stop has 2 forms. With `approval = "branch"`, SD941 gates the third record, and an approval commit of `plan.md` by an approver clears the count.

With `base`, no file of the branch holds a statement of the owner that an agent cannot write, so SD941 is not used. `next` stops the agent, and `finish` prints the line `Acceptance runs: <n>, <r> rejected` when the branch has 2 or more records. The merge of the pull request acknowledges the runs, as it acknowledges a deviation. The limit is 2 rejected records, with no key.

Where each code is raised:

- `finish`, step 5.2: it reads `<folder>/acceptance.toml` of the head. It stops at the first code that is not off. The order is SD927, SD928, SD929, SD930, SD931, SD932, SD933, SD941, then SD936 to SD940 ([invariants and deviations](#invariants-and-deviations-sd936-to-sd940)). SD934 comes last, with the deviations of the record (part 5.3 of step 5: the stop prints `step 5`).
- `finish`, step 5.5: it moves the record to `.spec-dna/accepted/<slug>.toml`, or to `<slug>-2.toml`, `-3` and so on if the file exists. It moves each record that the folder has, also in `lite`, with `acceptance` off, and for a plan of a version before 0.8.0. A rule that needs the record decides only whether `finish` stops. With no rule and no record, `finish` writes no archive file, as before. It stops before it writes if git ignores the path, and the message names the rule (`git check-ignore -v`).
- `check`, where the diff adds or changes a record, in the folder of a change or as an archive file. Here it raises SD928 and SD931 only, and SD932 with `approval = "branch"`. Thus the first of 2 acceptors can commit, and a code fix after a `rejected` record passes `check --staged`. The compare of the brief runs for an entry that the branch adds to the record of the folder. It does not run for an entry that the base already has, nor on an archive file.
- `check`, where the diff adds or changes the record with `approval = "branch"`, and where it deletes the folder: SD941 ([the stop rule](#the-stop-rule)).
- `check`, where the diff deletes the folder of a change that needs a record, and for a change that the branch added and deleted. Here it raises SD927. For the archive file that the diff adds, it raises SD929, SD930, SD933 and SD938. With `approval = "branch"`, it also reports SD932 and SD934. A branch-born change also gets SD910 (reason 7).

  `check --staged` reads the index, so the hash is the hash of the staged code. For a change that the branch added and finished, `check --staged` reads no deleted folder, so it reports none of these codes. Run `check` after the commit of `finish`. For a change whose folder the base has, `check --staged` reads the staged deletion and the staged archive file together.
- `check`, for each diff: SD935. It reports these items:
  - a changed or a deleted archive file
  - an added archive file with the wrong content (see the row of SD935)
  - where SD927 is raised, a record of the change that the diff adds outside the archive folder (a moved archive file)

  The compare of the content cannot run in a shallow clone that cuts the commits of the branch, because it needs the folder record. SD935 then reports the cut on the archive file. Its fix text asks for the full history (`fetch-depth: 0`) and says that the archive file must stay as it is. A repository that is not shallow is never cut.
- SD913 never reports `acceptance.toml` in the folder of a change or a file of `.spec-dna/accepted/`.
- The commits of the branch are the output of `git rev-list --reverse --first-parent <base>..<tip>`. The tip is `HEAD`. When `HEAD` is a merge commit with 2 parents and its first parent is the lifecycle base, the tip is the second parent. This merge is the test merge that a code host makes for a pull request, and it is not a commit of the branch.

  The compare of the brief reads these commits. To find the commit that added an entry, spec-dna reads the latest unbroken run of commits. The record of each of these holds an entry with the same role, session and brief. The commit that added the entry is the oldest commit of that run. A later commit of the record does not move it. An entry that no commit has takes the index with `--staged`, else the working tree.

- `accept` and `accept --brief` run in each profile. The codes decide only whether `finish` and `check` need a record.
- The record proves that the work is visible and bound to the code. It does not prove that the acceptor is not the builder. `session` and `agent` are claims, and the brief is a text that anyone can compute.
- The table `[[proof]]` of the record is a snapshot of the proof when `accept` ran. No check compares it with the proof states at `finish`. Since 0.11.0 its entries hold the count of the bound cases and one hash of their names, and SD944 compares them with the cases that the tree binds now, as a warning ([The drift of the proof](#the-drift-of-the-proof-sd944)). A record of the older form lists the names, and nothing compares them ([ADR 0059](adr/0059-proof-entries-hold-a-count-and-a-hash.md)).
- An archive file that a person or an agent writes by hand is not compared with the brief. SD935 compares its bytes with the folder record, and SD928 compares the brief only for a record in a folder. SD928 does not read the history of such a file for the rule "a rejected record cannot become accepted". The reason is that a hand-made file can have no history. The correct way is `finish`: it checks the brief and the history before it archives the record.

  A plan that a pin before 0.8.0 added needs no record. Thus `finish` runs only the structural rules of SD928 for a record in the folder. `check` still compares the brief of that record, and a wrong brief gives SD928 there.
- SD910 with the reason 7 (`approval = "branch"`, a change that the branch added and finished) is silent in one case. The case is a shallow clone that cuts the commit that added the change. This is the behavior of 0.7. No check reports it.
- On a test merge, the base must be the commit that the merge was made on: the default `origin/HEAD`, or `--base <that branch>`. With an older base (the commit where the branch forked, for example), `check` reads the commits of the main branch as commits of the branch. Then SD935 can report a good archive file. The tip rule cannot tell this case from a merge of the main branch into the branch by the parents alone. This is a known limit.

  SD935 can name an archive file with no folder record in the base or in the commits of the branch. Then `check` prints a note about the base ([check](commands.md#check)). Another finding of this case has no note.
- A depth-1 clone can have no merge base with the base. In such a clone, `check` skips all the change checks and prints a note that names `fetch-depth: 0` (the behavior of 0.7). SD928 and SD935 do not run there.
- After a squash merge on the main branch, `origin/HEAD` can be older than that squash. With such an `origin/HEAD`, `check` reads the main commits as commits of the branch. This is the limit of an older base, as above. A merge commit gives the same result.

  A clone of a local checkout whose default branch is old has such an `origin/HEAD`. It gives SD935 for each archive file that the squash commit brought, and SD929 where a later commit edited a path of `paths`. Then `check` prints a note ([check](commands.md#check)): pass `--base <the tip of the default branch>`, or run `git remote set-head origin <branch>` ([troubleshooting](troubleshooting.md#a-clone-reports-errors-in-spec-dnaaccepted)). The note changes no diagnostic.
- After a merge by rebase or a fast-forward merge, the folder record stays on the first-parent line. An old `origin/HEAD` then gives a false SD929 and no note.
- A document that the diff adds or edits after the acceptance, and that `paths` does not list, makes no record stale.
- A glob of `[owners]` for documents can name a role in the block `=== roles ===` of the brief of a change of documents only. The need of a role (SD933) reads the code paths of the diff, as in 0.8.2.
- A document that many changes edit, such as a CHANGELOG, makes an open record of documents stale when a base commit edits it. Accept again. For [merged work](#the-record-of-merged-work), a base commit that only adds lines, and brings back no removed line, does not make the record stale.
- An octopus merge has `HEAD` as its tip. Thus a test merge with more than 2 parents is read as a merge of the main branch into the branch.
- The compare of the brief (SD928) reads the key `[change] invariants` from `spec-dna.toml` of the commit that added the entry. Thus a key that a later commit sets does not change the brief of an older entry. If that file does not read, the compare uses the configuration of `HEAD`. The table `[owners]` follows the same rule. The block `=== roles ===` of the brief lists the roles that the table of that commit matches for `paths` of the record. The first line of the brief holds the roles of the entry, and the record keeps them.

## Invariants and deviations (SD936 to SD940)

These codes are new in 0.8.0. They are in the rule group `acceptance`, so a rule for the group `changes` does not change them. In `lite`, each of them is off. A rule for the group `acceptance` or for one code enables them there. The exceptions are SD936 and SD937, which also need the key.

The severity of SD936 to SD940 is an error in `standard` and `strict`. SD942 is new in 0.8.1, and it is a warning in these 2 profiles ([ADR 0003](adr/0003-distribution.md)). [The section `Invariants` of a spec](types.md#invariants) and [the section `Deviations` of a plan](types.md#deviations) describe the items.

| Code | Name | Severity | Meaning |
| --- | --- | --- | --- |
| SD936 | invariant-invalid | error | An item of `Invariants` has one of these problems. It is not `<doc-id>#<key>@<hash>` or `none`. It names no document or no requirement. It names a requirement that is not in a `rule` document. It names a rule that the delta of the same spec adds or removes. A rule that the change adds or removes cannot stay true across the change, so the message says to remove the item. Backticks around `none` or around a pin do not count. The item `none` stands alone. A section `Invariants` with no list item before the next heading gives SD936 too, if it has only text or no text. The message then says to write each item as a list item, or `- none`. An item in `[[...]]` gets a message that names the brackets. A spec of each status gives it, so the author sees it before the approval. It runs only with `[change] invariants = true` |
| SD937 | invariant-stale | error | The hash of an item is not the hash of the rule now (the hash that `spec-dna show` prints). The delta of the same spec can have a `CHANGE` line for the rule. Then the hash of the item must be the hash of that line. The line pins the old text, and after `finish` the rule has the new text. It is an error for a spec that the diff touches, and a warning for a spec that it does not touch, as for SD914. One function decides it for `check` and for the result of `finish`. The diff of the pull request can touch another open spec that pins a rule that this change changes. Then `finish` stops, as `check` gives an error. If the diff does not touch that spec, `finish` passes, and `check` warns until its author pins the rule again. It runs only with `[change] invariants = true` |
| SD938 | record-incomplete | error | The record has no answer for a declared invariant (an `[[invariant]]` entry with the same `<doc-id>#<key>@<hash>`). Or it has no entry for a deviation of the plan. That entry is a `[[deviation]]` entry with the same id, the same kind and the same text. In the text, each run of white space counts as one space. The message names the entry to add. It reads the invariants only with `[change] invariants = true`. An entry that no item names is no finding |
| SD939 | deviation-invalid | error | An item of `Deviations` is not `- <id> (<kind>): <text>`, has a kind outside `plan` and `spec`, or repeats an id |
| SD940 | deviation-unresolved | error | A `spec` item names no line of the delta of the spec and no change folder of the tree. It has no `Delta: <verb> <doc-id>#<key>` that matches a line of the delta, and no `Follow-up: <slug>` that names another folder of the `intent` layer. A code span reads as its text, so `` Delta: `ADD <doc-id>#<key>` `` and `` `Follow-up:` <slug> `` are valid. The message names the form that it found. This is a `Delta:` with no valid verb and target, or a `Follow-up:` with no slug. It can also be a word such as `(Delta:` or `delta:` that is no label |
| SD942 | deviation-id-repeated | warning | A later item of `Deviations` in the form `- <id> (<kind>): <text>` has the id of an earlier item. The code applies to a plan whose sections the rule of the pin (below) does not read. SD939 keeps the meaning of 0.7.1 for such a plan. But the brief gives the acceptor each item, and the record takes one `[[deviation]]` entry for each id (SD928). Give each item its own id, for example `<id>-2`. A plan that the rule of the pin reads gets SD939 and no SD942, so each item has one finding. SD942 reads the ids only, and it does not need SD939 to be on |

Where each code is raised:

- `check` reads the head tree for SD936, SD937, SD939, SD940 and SD942, in each diff and also with no base. The 5 codes need no base and no history, except the rule of the pin below.
- `finish`, step 5.2, and the record item `review` of `next`: they stop at the first code that is not off. These codes come after SD933, in the order SD936, SD937, SD938, SD939, SD940. Step 5.3 prints the `[[deviation]]` entries of the record ([finish](commands.md#finish)). When the record reads, part 5.3 prints the entries of the record only. SD938 stops first at a plan item that the record does not answer. `finish` does not stop on SD942: a valid record of an early plan needs no `[[deviation]]` entry.
- `accept`, `accept --brief` and the record item `review` of `next`, with no record. The acceptor edits neither the spec nor the plan. Thus a finding of SD936, SD937, SD939, SD940 or SD942 that is on goes to the builder first. `accept` refuses with exit code 1 before any write. `next` names the builder and the finding, also for a record with an edit that `HEAD` does not have ([next](commands.md#next)). For a repeated id, the messages of SD939 and SD942 name the fix: give each item its own id.
- `check`, where the diff deletes the folder of a change that needs a record, and for a change that the branch added and deleted. Here it raises SD938, on the archive file. The items come from the newest spec and plan of the branch. The reason is that the plan of the base tree may lack a deviation that the work added. After `finish`, the record is the only carrier of the deviations.
- One function reads the items for `accept`, the brief, SD928, SD938 and `finish`, so they agree. An item that is not valid gives no entry. `accept` refuses while it stands, and SD936 or SD939 reports it.

This is the rule of the pin. A spec or a plan that a commit added when `spec-dna.toml` pinned a version before 0.8.0 keeps the meaning of 0.7.1. A section `Invariants` or `Deviations` of such a file is plain text. It gives none of SD936, SD937, SD939 and SD940. `accept` writes no entry for it in the skeleton and the brief, and SD938 asks for no answer. SD942 is the one code that reads only such a file: it reads the ids in the section `Deviations` of such a plan.

One function reads the rule for `check`, `finish`, `next`, the skeleton and the brief. With a lifecycle base, the commit that added the file is the newest one in the history of the base. A file that the base lacks is a file of the branch. With no base, `check` reads the history of `HEAD`, as it does for SD923 and SD924. The parser also reads the 2 sections only at a heading of level 2, so the tasks of a plan of 0.7.1 never change.

A file that a commit of the branch added follows the pin of that commit. A pin of 0.8.0 or later gives the rules of 0.8.0, and an earlier pin keeps the meaning of 0.7.1. A shallow clone with no such commit, and a commit with no pin, also give the rules of 0.8.0.

A project that only runs `upgrade` gets no new error. Without the key, SD936 and SD937 are off, and the deviations are read only in a new plan. An open change whose early plan repeats a deviation id gets the warning SD942. A plan of the base has the finding in the base too, so it is not new.

- The record answers each invariant, and the acceptor states `held`. No check proves that `held` is true, and no check proves that the spec names every rule that applies.
- The list of deviations is not proved to be complete: the acceptor compares it with the diff, and can miss one.
- With `approval = "base"`, the merge of the pull request acknowledges a deviation, and no check asks a person for it. With `approval = "branch"`, SD934 asks for [the acknowledgement](#the-acknowledgement-with-branch) of an approver.

## Checks of the layers and of the requirement text

[profiles.md](profiles.md) gives the severity of each code in each profile. The rule group is `layers`.

- SD901. The graph of the layers gives the direction. A document can link a layer that its own layer moves into. It can also link a layer that lists its own layer in `linked-from`.
- A rule that links an intent gives SD901, because an intent moves into a rule, and a finished intent is deleted. An accepted decision that links an intent in its locked text gives SD611, not SD901. In an amendment section, a link to an intent gives SD901. Name the intent as plain text there.
- SD902. `max-docs` and `max-chars` of a layer set the limits. The default graph gives limits to `foundation`, `rules`, `intent` and `pending`. A project that has no `[layers]` table gets these limits.
- SD903. The check reads the text of each recognized requirement. It ignores link destinations, autolinks, bare URLs, code spans and `[[id]]` references. It matches whole words, in any case.
- SD903 dates. A date is `YYYY-MM-DD`, `YYYY/MM/DD`, `D.M.YYYY`, `D/M/YYYY`, `D Month YYYY`, `Month D, YYYY` or `Month YYYY`. The month has its English name, and the year is from 1900 to 2099. A duration such as "30 days" is not a date.
- SD903 phrases. The default phrases are "previously", "formerly", "no longer", "used to", "was changed", "before this change" and "after this change". `[lint] history-terms` replaces them. The key does not change the dates. `used to` after a form of "be" ("SHALL be used to") is not history.
- SD903 false matches. The match does not use the meaning of the sentence. "no longer than 2 seconds" matches "no longer", and "round 2 decimals" matches `round <n>`. To avoid such a match, rewrite the sentence, or list your own phrases in `history-terms`.
- SD907. Run `spec-dna adopt --dry-run` to see the candidates ([commands.md](commands.md#adopt)). A new rule with no `applies-to` also clears the finding.
- SD904. The table of terms has the header cells `Term` and `Forbidden synonyms` (in any order). spec-dna splits a cell of synonyms at `,` and `;`. A synonym that matches a whole phrase of the requirement text gives SD904. The target of the diagnostic is `<key>:<synonym>`.

## Checks of the change lifecycle

The checks of the change codes read these trees:

- SD905 (the delta part), SD912 (the count), SD914, SD919, SD920 (the absent decision), SD922, SD925, SD936, SD937, SD939, SD940 and SD942 read one tree. They need no base and no history.
- SD923 and SD924 read one tree. They need no base. For a plan with a finding, they also read the history of that plan. This is the commit that added it, and the pin of `spec-dna.toml` in that commit ([SD923](#checks-of-the-change-lifecycle)).
- SD926 reads `spec-dna.toml` only. It needs no base and no history. The hidden address of a person, such as `1234+name@users.noreply.github.com`, is not on the list. The target is the item as the file writes it, and the compare of the address ignores case.

  SD926 is not a state code. It is new when the configuration of the base does not list the address. Against a base that lists it already, `check` shows it only with `--all`.
- These codes compare the head with the lifecycle base. They do not run if git cannot name this base:
  - SD905 (the part for a change with no delta);
  - SD906;
  - SD910, SD913, SD915, SD916, SD917 and SD918;
  - SD943 ([an approved artifact that changed](#an-approved-artifact-that-changed-sd943));
  - SD920 (a decision that is not `accepted`);
  - SD921;
  - SD927 to SD931, SD933 and SD935 ([the acceptance record](#the-acceptance-record-sd927-to-sd935));
  - SD938 ([invariants and deviations](#invariants-and-deviations-sd936-to-sd940)).
- SD911 reads the base and the history.

The lifecycle base is the merge base of `--base` (or, without it, of `origin/HEAD`, or of the branch of `[change] base`) with `HEAD`. The later merge base with `origin/HEAD` replaces an older `--base` ([commands.md](commands.md#check)), so the walk of SD910 does not read merged pull requests. The diff is the working tree (with `--staged`, the git index) against it. The diagnostics of the checks of the diff are always new.

A check reads the artifacts of a change from the head tree. If the diff deletes the folder of a change, it reads them from the base tree. With `[change] approval = "base"`, it reads each approval from the base tree only, so an approval in the same pull request does not count. With `"branch"`, SD910 also reads the commits of `base..HEAD` (see SD910 below).

The changes of a diff are these:

- The folders of the `intent` layer that the diff touches.
- The changes that a commit of the branch added and the branch finished, and that neither tree has (a branch-born change). The check reads their newest artifacts from the history.
- The changes whose `Files` match a changed path.

A diff with no change is a small fix. SD910 and SD913 do not apply to it.

A change whose intent has the status `closed` does not proceed, so its spec gives none of these diagnostics.

- SD905:
  - The check counts the documents that the valid delta lines of a spec name. A document that the lines name more than once counts once. A document that does not exist yet (an `ADD` line) counts.
  - More than `[change] max-fanout` (default 8) documents give one diagnostic for the spec.
  - For a change with no delta line, the check counts the changed requirement documents of its diff. The diagnostic is on its intent.
  - With more than one change in the diff, a document belongs to the change whose `Files` match it.
- SD906:
  - The check runs where the diff deletes the folder of a change: the commit of `finish`, and a change that the branch added and deleted. It runs nothing where the diff deletes no such folder. A change with a `closed` intent counts too, because its lines stay broken also then. `check --staged` reads the index.

    For a change that the branch added and deleted, the check needs the commit of the deletion. With the deletion only staged or in the working tree, the folder is still in the tip commit, so `check --staged` reports nothing for it. Run `check` after the commit.
  - It reports each line that has the full path `<intent folder>/<slug>` of a deleted folder. The line is in a tracked file that is no document, in the head tree. After the path, the line ends, or there is a character that is no letter, digit, `-` or `_`. Before the path, the line starts, or there is a character that is no letter, digit, `-`, `_`, `.` or `/`.

    A line that names `docs/intent/dose-2`, `xdocs/intent/dose` or `other/docs/intent/dose` gives no finding for the folder `docs/intent/dose`. The search skips the documents of the corpus, the folder itself and `.spec-dna/`. A file that git does not track is not read.
  - There is one diagnostic for each line. `check --json` lists each one. The plain output groups the lines of a code with more than 10 warnings into one count. The message is ``the line names the folder `<folder>`, which the diff deletes (the change `<slug>` finished); name the change as plain text, or link the document that took its delta``. The target is the folder. Each finding is new, because the base has the folder.
  - `finish` uses the same search, and its warning names SD906 ([commands.md](commands.md#finish)). The search runs one `git grep` for each deleted folder.
  - Known limit: the search finds only the full path from the repository root. It does not find a relative link in a file outside each root, such as `src/README.md` with `../docs/intent/x/plan.md`. A Markdown file in a root is a document, and SD612 and step 0 of `finish` read its links.
  - The severity is `off` in `lite`, and `warning` in `standard` and `strict`. A `[rules]` entry sets it, for example `SD906 = "error"`.
- SD912:
  - The limit is `max-started` of the layer that has the type `intent` (3 in the default graph). A layer with no `max-started` has no limit.
  - The check counts the intents with the status `accepted`.
  - The diagnostic is on `spec-dna.toml`, so the rules of a root do not apply. Its target is `<layer>:max-started`.
  - The diagnostic is new if the head has more such intents than the lifecycle base has, and the head is over the limit.
- SD910:
  - The order of artifacts is `intent.md`, then `spec.md` (for `higher-risk`), then `plan.md`, then code. Code is a changed file that no layer owns.
  - The check applies these rows:
    - `intent.md` needs nothing.
    - `spec.md` needs an `accepted` intent.
    - `plan.md` needs an `approved` spec for a `higher-risk` change, and an `accepted` intent for another change.
    - A path that a `Files` item matches needs an `approved` plan. If more than one change matches the path, one approved plan is enough.
  - A `spec.md` or a `plan.md` with the status `draft` needs no approval of the artifact before it. Code under `Files` still needs an `approved` plan.
  - With `approval = "base"`, the rows read the base tree. With `approval = "branch"`, they read the base tree and the approval commits of the branch.
  - A branch-born change gives one diagnostic on its intent, because the base tree has no approval for it.
  - SD910 follows `[change] gate`, and a rule in `[rules]` has priority over the gate. A deleted artifact is not an edit.
  - The approval commit (`approval = "branch"`):
    - `check` walks the commits of `base..HEAD` from the oldest. The order of the commits counts, and their date does not.
    - An approval commit is not a merge commit, and the e-mail of its author is in `[change] approvers` (the compare ignores case). It changes one artifact file only, and it changes the `status` line only. The new status is `accepted` for an intent and `approved` for a spec or a plan.
    - The scope of a plan that an approval commit of the branch approved is its `Files` at that commit. A path that a later commit adds to `Files` has no approved plan (reason 8), unless the base tree approves the plan and its `Files` in the base tree have the path. A plan that the base tree approves keeps the rule of 0.6. With no approval commit of the plan in the branch, its scope is the `Files` of the head, and SD913 warns on a widened scope. With approval commits of the plan in the branch, the plan of the base tree also clears each path of its own `Files` that an approval commit of the branch does not have. Reasons 2 and 9 do not change.
    - Each status that the branch sets (`accepted` or `approved`) needs an approval commit that set it, also when no later work depends on it.
    - The check needs the full history. A shallow clone, and a merge commit that merges another branch, stop the rule, and SD910 then reports as with `approval = "base"`. In a shallow clone, the base can be known while the merge base is not reachable. Then SD910 reports reason 5 for each change that needs an approval. An unknown base (no `origin/HEAD` and no `--base`) gives no change check and a note, as in 0.6.1. A merge of the base into the branch, and the test merge of a code host, do not stop it.
    - A change that the branch adds and finishes gives SD910, also when approval commits exist. The record of `finish` needs the approvals in an earlier pull request.
    - An approval commit of the branch holds only while the artifact keeps its approval status at the head. The head is the working tree, or the index with `--staged`. A later commit can return the artifact to an earlier status, for example a plan to `draft` after the code. Then SD910 gives reason 9 to the work that used the approval.

      Work after that commit and before a new approval commit gives reason 9 too. A new approval commit clears the work after it. An artifact that the head does not have, such as a folder that `finish` deleted, keeps its approval.
    - An approval from the base tree does not follow this rule: SD401 reports the step back, and the work before it stays clear.
    - With `approval = "base"`, a `draft` plan in the head gives SD910 for its code, because the base tree has no `approved` plan.
    - An author e-mail is not a proof. The code host stays the control: `CODEOWNERS`, a protected default branch and required signed commits.
  - The message of SD910 names one reason of 9:
    1. The base tree has no approval.
    2. No approval commit comes before the work.
    3. The author of the approval commit is not an approver.
    4. The commit changes more than the `status` line.
    5. The clone is shallow.
    6. A merge commit stops the rule.
    7. The branch added and finished the change.
    8. The path is not in the `Files` of the plan at its approval commit, and not in the `Files` of a plan that the base tree approves.
    9. A later commit returned the artifact to an earlier status after its approval. The message names the first commit that changed the status after the approval commit, or the working tree. For the working tree, the message also says how the commit of the step back passes a hook that runs `spec-dna check`. Skip only that hook for this commit, name the skip in the body, and make the approval commit next. A commit of the history gets no such text, because its hook already ran.
  - `check --json` has the field `approvals`: the approval commits that cleared a gate ([commands.md](commands.md#check)).
- SD913:
  - The scope of a change has these parts:
    - its folder;
    - the documents that its delta and `Interfaces` name;
    - the paths of its `Files`;
    - the `Files:` paths of the tasks of its `Order`.
  - A `Files` item is a glob from the repository root. It is in a code span, or it is a plain path ([Files and paths](types.md#files-and-paths)). A final `/` matches the folder.
  - If the diff deletes the folder, the scope has the paths of the base tree. It also has the paths of the newest version of the plan and the spec on the branch before the deletion. So a plan that the pull request of `finish` adds or edits is in scope.
  - The scope reads committed branch text only. These 3 cases give the scope of the base tree alone, and SD913 can then give a diagnostic:
    - a partial clone without the blobs;
    - an edit that no commit holds;
    - an edit that a side branch made and merged after `finish`.
  - If a plan lists no path, and it has an item that is not a path, the message names the first such item. Its `Files` section can have a paragraph and no list item. If this paragraph is not in the `none` form, the message says: "the section `Files` has a paragraph and no list item; write the paths as a list, or write `- none`". In the `none` form, the first word is `none`, followed by `:`, `.` or the end of the paragraph ([Files and paths](types.md#files-and-paths)). SD915 gives the same text.
  - For a change with no delta, a requirement document is in scope only if `Files` lists it.
  - SD913 gives one diagnostic for each path outside the scope of every change of the diff, also for a path that is deleted. It does not report a generated index. It does not report a file of the tool (the list of SD503), a path of `shared-paths` or a roll-up document.
  - SD913 runs only when at least one change of the diff has a `plan.md` and the diff touches its folder or the branch added it. A change that only its `Files` match does not start the check, but its `Files` stay in the scope. A pull request with the code of a change and no edit of its folder gets no SD913. Tick the task in the pull request of the code.

    A `draft` plan is a plan, and so is a plan with `- None.` under `Files`. A change also has a plan if the base tree has its `plan.md`, so a branch that deletes the plan does not turn SD913 off. Before a plan exists, a change has no `Files`, so it has no scope to check against. Thus an edit of another document (such as the questions or the roadmap) or of a spike gives no SD913 during `clarify`.
  - The check reads the plan in the tree that SD913 reads for the change. This is one of these:
    - the head tree
    - the base tree or the newest branch text, for a folder that the diff deletes
    - the newest branch text, for a change that the branch added and finished

    A change that its `Files` matched has a plan.
  - When a change of the diff has a plan, the rule applies to each path outside the scope of every change of the diff. The scope of a change with no plan (its folder, and the documents that its delta and `Interfaces` name) still counts. An edit that belongs to a change with no plan, next to a change with a plan, still gives SD913. Keep one change in a branch.
  - The warnings return when the plan arrives in the same branch, because the diff against the base still holds the edits of `clarify`. List such a path in `Files`, or merge the edits of `clarify` in a pull request of their own.
  - Code that a branch edits before any plan exists gets no signal: SD910 needs `Files`, and SD913 needs a plan. The review of the pull request is the control.
- SD917:
  - The rows `layer-delta`, `layer-diff` and `path` give the floor `higher-risk` in these cases. They set the minimum class, and the class for the acceptance reads only them:
    - A delta line targets a document of a layer of `[change] high-risk-layers`.
    - For a change with no delta line, the diff changes, adds or removes a requirement of such a layer.
    - The diff, or `Files`, has a path that a glob of `[change] high-risk-paths` matches.
  - The row `watch` gives the floor `higher-risk` when a path of the diff that belongs to the change matches a glob of `[change] watch-paths`. At the moment `plan`, an item of `Files` that matches a glob counts too. The row `size` gives the floor at the moment `code`, when the diff of the change has more files or more lines than `[change] large-change`. SD917 reads each of these rows only when the configuration of the head has its key. They do not change the class for the acceptance. [The table `change`](config.md#the-table-change) gives the files of the tool that they skip.
  - The reason of the row `size` is ``the diff of the change has <n> files and <m> lines without the files of the tool, more than `large-change` (<files> files or <lines> lines)``.
  - The rows `watch` and `size` apply only to a change of the branch ([The change of the branch](commands.md#the-change-of-the-branch)). Another started change gets neither row, also when its `Files` match a path of the diff. A diff with no change of the branch gives no SD917 for these 2 rows. [classify](commands.md#classify) shows them in the block `diff`.
  - For the rows `layer-delta`, `layer-diff` and `path`: with one change in the diff, the whole diff belongs to it. With more, a path belongs to the change whose `Files` match it. For the rows `watch` and `size`: with one change of the branch, the whole diff belongs to it. With more, a path belongs to each change of the branch whose folder or `Files` hold it. A change of the branch that the diff does not hold gets none of the rows `layer-delta`, `layer-diff` and `path`.
  - An intent with the class `routine` (also an absent `class`) gives one diagnostic on the intent. When only the 3 rows of 0.8.2 apply, the message and the fix are those of 0.8.2.
  - When the row `watch` or `size` applies, the message is ``the class of the change `<slug>` is `routine`, below the proposal `higher-risk`: <reason>; <reason>; <reason>; and <n> more; does an approved higher-risk design hold the contract of this change?``. It names at most 3 reasons, in the order of the rows. The part `and <n> more` shows only when more rows apply. The target is the target of the first reason: the id, the glob or `large-change`.

    The fix says to raise the class. It also says that, where only the rows `watch` and `size` apply, an accepted decision can hold the contract of the change. In that case, name it in `implements:` of the intent, and approve the intent again.
  - An `implements:` that counts removes SD917 only where each row that applies is `watch` or `size` ([The field `implements`](types.md#fields-of-an-intent)). It never removes a row of 0.8.2. When it does not count, the message ends with ``; `implements: <id>` does not count: <cause>``. The cause is ``it names no decision with the status `accepted` in the base``, ``no approval of the intent holds it`` or ``it lifts only the rows `watch` and `size` ``.
  - A diff with no change has no intent. It gives SD917 for each path of `high-risk-paths`, and for each document that has a changed requirement in a layer of `high-risk-layers`. It reads no row `watch`, `size` or `owner`.
- SD914:
  - The check reads each item of `Delta` in the order of the file, and it reports the first problem of an item:
    - The form is not `ADD <id>#<key>: <text>`, `CHANGE <id>#<key>@<hash>: <text>` or `REMOVE <id>#<key>@<hash>`. Or the item has a nested list, or a second line names the same key.
    - The document of the target does not exist (an `ADD` line can name a new document), or its id names several documents.
    - The document has no valid type, or its type holds no requirement. Only `requirements`, `interface` and `rule` hold requirements.
    - The layer of the document is not in the `moves-to` list of the `intent` layer. A new document gets its layer from its id, as `finish` writes it at `<id>.md`.
    - The key exists for `ADD`, or it does not exist for `CHANGE` and `REMOVE`.
    - The hash is not the hash that `show` prints. It is also not the hash without link destinations (a `mv` that rewrote a link keeps the line).
  - The check skips a line that the head already applies. For an `ADD` or `CHANGE` line, the requirement has the text of the line. For a `REMOVE` line, the base has the key and the head has not.
  - An item of `Interfaces` has one of 3 forms:
    - `CHANGE <interface id>: <text>`. The id must name a document of the type `interface`.
    - `ADD <interface id>: <text>`, for a new interface. The id names an `interface` document, or it names no document and its place gives the type `interface`. Else the message says "the place of `<id>` gives the type `<type>`, not `interface`".
    - One item whose first word is `none`, followed by `:`, `.` or the end of the text ([the `none` rule](types.md#the-none-rule)). The section then states "no interface", and it gives no SD914.
  - An `ADD` item needs the document in the head tree, or a delta line `ADD <id>#<key>` that adds it. This rule applies when `finish` runs, or when the diff deletes the folder of the change. Else SD914 says "the spec adds the interface `<id>`, and the tree has no such document; write it in this pull request, or add its requirements with `ADD <id>#<key>` lines". A document that the diff adds is a change of the interface, so the rule "the diff changes the interface" holds.
  - The target of the diagnostic is `<id>#<key>`. For an `Interfaces` item it is the id, and for an invalid form it is the text of the item.
  - `check` reports SD914 as an error (in the profiles that make it an error) for a spec that the diff touches. It reports a warning for another spec. It also reports a warning for each spec when git cannot name the lifecycle base. This is the merge base with `--base`, with `origin/HEAD` or with the branch of `[change] base`.
  - The check that the diff changes an interface of `Interfaces` is part of SD914 too. The pull request must change the interface document, or a file that it cites.
  - `finish` runs this check. `check` runs it for each change that the diff deletes and whose base status is not `closed`. It reads the spec of the base tree, and the diff of the head against the lifecycle base.
- SD918. A change that adds an incident must add an eval for it.
  - The check lists the incidents that the diff adds. Such an incident is a document of type `incident` that has these 3 properties:
    - The diff adds its path.
    - Git does not detect it as the target of a rename.
    - The lifecycle base has neither its id nor its aliases (`spec-dna mv` writes the old id as an alias).
  - So a move of an incident, also to a path with another id, gives no SD918.
  - An untracked file in the working tree is not a rename target. So a move that is not staged and not committed gives SD918, unless the new file keeps the old id as an alias.
  - The diff must also add or change a `*.json` file directly in `[evals] dir`. A changed eval counts. A deleted eval does not count. A file in a subfolder (`results/`, a fixture) does not count.
  - The check gives one diagnostic for each added incident, on line 1 of the incident, with its id as the target. The diagnostic is always new.
  - `policy = "none"`, the profile `lite` and a configuration with no `[evals]` disable it.
- SD919. Each open concern (a task list item with an empty box) of an `approved` spec gives one diagnostic. A resolved concern, an item with no box, and a spec with another status give none. One item whose first word is `none`, followed by `:`, `.` or the end of the text, is no open concern ([the `none` rule](types.md#the-none-rule)). An example is `- [ ] None.`.
- SD922. Each open question (a task list item with an empty box in `Open questions`) of an `approved` spec gives one diagnostic. A resolved question (`- [x]`), an item with no box, and a spec with another status give none. One item whose first word is `none`, followed by `:`, `.` or the end of the text, such as `- [ ] None.`, is no open question. `Concerns` and `Open questions` are 2 sections: an open concern gives SD919, and an open question gives SD922.
- SD923:
  - The check reads each task of the section `Order` of a plan whose status is `approved`. A `draft` plan is not checked, so a plan of 0.6.1 gives no new diagnostic until it is approved. The plan of a change whose intent is `closed` is not checked. A task whose id an earlier task has is not checked.
  - A task needs 2 labels:
    - `Files:` lists the exact paths of the task, or `none` (`Files: none.`). The paths follow the rules of [Files and paths](types.md#files-and-paths). `[` and `]` are plain characters, so `app/[id]/page.tsx` is an exact path. A path with `*` or `?`, a path that ends with `/`, and a path that names a folder of the tree are not exact. The check reports them as a glob or a folder.

      A label with no path and with text that is not in the `none` form is also not valid. In the `none` form, the first word is `none`, followed by `:`, `.` or the end of the text.
    - `Verify:` has a command in a code span, or the check in words.
  - A third label is a problem if it is empty: `Skip:` needs a reason (`Skip: the store keeps the old alert.`). A task with an empty `Skip:` is not skipped. A skipped task still needs `Files:` and `Verify:`, because the plan was approved with them. `Hours:` is not checked here: `finish` reports an invalid value.
  - One diagnostic names each problem of the task, and the fix of each. Its target is the id of the task. An empty `Skip:` gives the problem ``its `Skip:` has no reason`` and the fix ``write the reason after `Skip:` ``.
  - A plan of 0.6 can have the labels already, but the text does not show the version. Thus the history shows it. For an `approved` plan with a finding of SD923 or SD924, `check` reads 2 things. These are the newest commit that added the plan (`git log -1 --diff-filter=A --no-renames`) and the pin of `spec-dna.toml` in that commit. A pin before 0.7.0 skips both codes for the plan. A plan that is not committed, a clone that is shallow and a commit with no pin give the current form.

    When a skipped diagnostic would show (it is new, or `--all` is set), `check` prints one note on stderr. The note gives the plan, the pin, and the number of tasks with a finding. The note is not in `--json`. To check the plan, give each task exact paths in `Files:` and one `Verify:`.
- SD924. The check reads the same tasks as SD923. It counts the distinct paths of the label `Files:` of a task, and it gives one diagnostic if the count is above `[change] max-task-files`. The target is the id of the task. A task of 3 paths or less and one `Verify:` is the size that a person can review.
- SD925. The check reads the items of `Concerns` and `Open questions` of each spec, in each status. An item with no task box gives one diagnostic. The target is the text of the item (80 characters at most).

  A section with one item whose first word is `none`, followed by `:`, `.` or the end of the text gives none. The message of `Open questions` names SD922, and the message of `Concerns` names SD919. The spec template writes a box.
- SD920. Each `[[id]]` of `Decisions` in an `approved` spec must name a document. A fragment and a label are not part of the id. If the diff deletes the folder of the change, or `finish` runs, each such decision must also have the status `accepted`. The check reads the spec from the base tree, and the decision from the head tree.
- SD915:
  - The check applies to a change that the diff deletes: the base tree has its folder, and the head tree has not.
  - A change whose base status is `closed` gives no SD915, SD916 and SD920, because it is dropped, not finished.
  - The check reads the delta and `Files` from the base tree. So an edit of the spec or the plan in the same pull request has no effect on them. The tasks are the one exception: the check reads the tasks of the newest plan of the branch, so a tick of the branch counts.
  - A change with a delta gives one diagnostic for each line that the head does not apply. An `ADD` or `CHANGE` line needs the requirement with the text of the line. A `REMOVE` line needs the key to be absent. A `REMOVE` line for a key that neither tree has gives no SD915.
  - A change whose base status is `accepted` also gives one diagnostic on its intent for its open tasks. This is so also when the diff edits code or applies the delta. New in 0.9.3.
    - The newest plan is the last text of `plan.md` in the commits of the branch before the deletion, else the plan of the base tree.
    - A task is open when all these are true: it is not done; it is not skipped with `Skip:`; it is not a duplicate; it does not name `spec-dna finish <slug>` (or `spec-dna accept <slug>`, where the acceptance is on). `finish` stops at step 0 on the same tasks.
    - A task that is open in the approved plan and that the newest plan does not have, by its id, is open too. The message marks it with `, which the branch took out of the approved plan`. The approved plan is the plan of the base tree. With `[change] approval = "branch"`, it is the text that an approval commit of the branch approves.
    - A change of `spec-dna.toml` does not hide the deletion that comes with it. For the folder of an `accepted` change, each SD915 takes the stricter severity of the configuration of the lifecycle base and of the head, and runs when either has a delta policy. A pull request that moves the pin gets the configuration of the head only. With no `--base`, a `policy = "none"` that an earlier commit of the branch set also hides it: `check --base` still reports.
    - The diagnostic names the tasks. To pass, do each task or close it with `Skip: <reason>` in an earlier commit, then run `finish`. To drop the change, set the intent to `closed` in an earlier pull request.
  - SD915 also reports an `accepted` change that stays and loses an artifact: its `intent.md`, or a `spec.md` or `plan.md` that is `approved` in the base. Only `finish` removes an artifact of a started change. A `draft` spec or plan can go. It also reports an intent that leaves the status `accepted` for another one than `closed`, and a spec or plan that leaves `approved`, at each severity of SD401. It reports an artifact that gets another type, with `type:` or by the configuration, and an artifact that a change of `spec-dna.toml` with the same pin hides.
  - A change with no delta line and no task, or with no plan, gives the diagnostic when the diff changes none of these 2 items:
    - a requirement hash;
    - a path that the plan matches (outside the folder).
  - A change whose base status is `draft` is not started. With no delta line, it gives the diagnostic when the diff changes none of those 2 items and the newest plan has no task or an open task.
  - `check` does not see which program deleted the folder. It reads what `finish` leaves: closed tasks, the delta in the head, and the acceptance record. One commit that holds both the ticks and the deletion, from a local squash or a merge queue that squashes, gives SD915.
  - The paths of the plan are the section `Files` and the `Files:` paths of its tasks.
  - The plan of the base tree can list no path, and have an item of `Files` that is not a path. Then the message names the first such item.
  - A pull request that sets `closed` and deletes the folder gives SD915, because the base status is not `closed`. Set `closed` in an earlier pull request, and merge it.
- SD916:
  - The check applies to the same deleted change, and `finish` calls the same code.
  - With a delta, it checks the requirement of each `ADD` and `CHANGE` line that the head applies. A line that the head does not apply gives SD915.
  - With no delta, it checks each requirement that the diff changes or adds, in a document that `Files` lists. With one change in the diff, it checks a document of any path.
  - A requirement has evidence in one of 3 cases:
    - A full `covers:` tag of a test file names it.
    - It has a `verified-by` marker.
    - Its document has `verified-by` in the front matter.
  - A tag `covers: partial <doc-id>#<key>` is not evidence, also next to no other evidence. A full tag or a `verified-by` of the same requirement is evidence, also next to a partial tag. If only a partial tag names the requirement, the message names the first such tag and says so.
  - The diagnostic is on the requirement, and its target is `<id>#<key>`.
- SD911:
  - A started change is a change with an `accepted` intent.
  - The `stale-days` key of the `intent` layer sets the limit (14 in the default graph). A layer with no `stale-days` has no check.
  - The check compares 2 committer dates:
    - the date of the lifecycle base;
    - the date of the newest commit that touched the folder of the change or a `Files` path of its plan.
  - One `git log` pass reads all the dates. The result never reads the clock or the time zone.
  - A change with no commit (an uncommitted folder) is not stale.
  - The check needs a real merge base. It is silent when git cannot name one, and the note about the base appears.
  - SD911 is a state code. It reports the state of the tree, so it is never new, except for an error that a change of `spec-dna.toml` raised ([the gate](#the-gate)). `check` shows it only with `--all`, and the command `status` shows it.
  - A shallow clone has fewer commits, and its oldest commit shows every file as added. Thus a shallow clone can hide a stale change. It never reports a change that is not stale in the full repository.
- SD921:
  - The check compares each requirement of the base with the requirement of the head that has the same key. It applies the aliases of `mv`. A requirement has changed if the hash of its text, without link destinations, is different.
  - A key that has no match on the other side was added or removed. A move or a split with `spec-dna mv` keeps the keys through aliases, so it gives nothing. A split by hand with no alias gives 2 diagnostics (an added key and a removed key).
  - SD921 gives one diagnostic for each document.
  - It compares with the lifecycle base (the merge base of `--base`, of `origin/HEAD` or of the branch of `[change] base`, with `HEAD`). It does not run when git cannot name that base.
  - A document that the `Files` of a plan lists gives nothing in 2 cases:
    - The change is in the diff.
    - The base tree has the change with an `accepted` intent and an `approved` plan.
  - The diagnostic is also off in the `lite` profile and with `[change] policy = "none"` (no rule enables it).

### Checks of the evals

SD506 needs the table `[evals]`, with any `[change] policy`. It reads the files of `[evals] dir`:

- Each `*.json` file directly in the folder goes through the validator of `spec-dna eval run`. The first broken rule gives one diagnostic for the file, on line 1. The diagnostic has the path of the file as its `doc`. The key of the rule is its target (`file` for a rule of the whole file). So 2 files that break the same rule give 2 findings.
- The file `<dir>/check.sh` must exist. If it is absent, one diagnostic is on `<dir>/check.sh` with the target `check.sh`.
- The check reads the working tree, with the untracked files that git does not ignore. With `--base`, it reads tracked files only, and with `--staged`, the git index.
- The base findings use the `[evals]` table of the base, so only a new finding fails the gate. A base with no table has no findings.

### Stops of `finish`

`spec-dna finish <slug>` ([commands.md](commands.md#finish)) stops at the first step that fails, and then it writes nothing. A stop does not follow the profile, a `[rules]` entry or the policy `none`: each diagnostic of a stop is an error. The steps and their reasons are these:

| Step | Stop |
| --- | --- |
| 0 | A document outside the folder links into it: a Markdown link or image, `[[id]]`, `depends-on`, `supersedes` or `from`. `finish` reports each reference as SD101 (an id) or SD102 (a link), and `check` reports it as SD612. A stub, a generated index and the locked text of an accepted decision are not sources. This step also stops when git does not track the folder, or the folder differs from `HEAD`. A difference is an edit that is not committed, or an untracked file. This stop has a reason and no diagnostic |
| 1 | The intent is not `accepted`, or the plan is not `approved`. Or the spec is not `approved` (for a `higher-risk` change, and for a spec that has a delta line). A `closed` intent passes: `finish` then deletes the folder and does nothing else |
| 2 | SD919 (an open concern), SD922 (an open question) or SD920 (a needed decision that is absent or not `accepted`) |
| 3 | SD914: a delta line is not valid, or its target is absent or in a layer that `moves-to` does not allow. Or its hash is not the hash of the requirement. SD914 also reports a delta that differs from the delta that the base tree has (an approved delta must not change). It also reports an interface of `Interfaces` that the diff does not change. It also reports an `ADD` item of `Interfaces` whose document the tree does not have and no delta line adds |
| 4 | The result would not give the result of a delta line (`check` would report SD915), or two lines edit the same lines of a file |
| 5 | Step 5.1: with `[evidence] reports`, a test report is missing, stale or unreadable (SD613, SD614 or SD615), or a rule makes SD622 an error. SD916: a requirement that the change adds or changes has no evidence. SD617 (step 5.4): it has a tag, and no bound test case passed in the reports. SD620 (step 5.4): with `[evidence] reliable-for`, a requirement passed fewer times than `[evidence] reliable-runs`. SD621 (step 5.4, only on a line that is an error): a tag of the requirement has a weak bind. SD624: a bound case failed, and the requirement itself is added or changed in the result, or the diff touches its test or its tag. SD624 also comes from the check of the result, which counts an error that the result adds, for example where SD617 is off. Step 5.2 stops on SD927, SD928, SD929, SD930, SD931, SD933, SD936, SD937, SD938, SD939 or SD940. A change that needs a record has none, or the record is not valid, stale, rejected, self-accepted or short of acceptors. These codes also stop where a section `Invariants` or `Deviations` is not valid or is not answered. SD932 or SD941 (step 5.2, with `[change] approval = "branch"` only): a commit of the record is not valid. Or the record comes after 2 rejected records and no approval of the plan. SD934 (step 5.3, with `branch` only): a deviation has no acknowledgement of an approver. Step 5.5: git ignores the path of the archive file, or the path has a link. Step 5 also stops when the result adds an error. The only exceptions are SD305 for a new document, and SD641 and SD642 for a due roll-up document that `finish` leaves stale. For SD305, the author adds the sections that the root requires |

The base of step 3 is the merge base of `--base` (or of `origin/HEAD`, or of the branch of `[change] base`) with `HEAD`, for each policy. An `accepted` change needs it, and without it `finish` exits with code 3. A change that the base tree does not have was added in the same branch: step 3 compares its delta with the newest approval commit of the spec in `base..HEAD`, and with no such commit there is no approved text to compare.

### Locked references

A reference in the locked text of an accepted decision gives no SD101 and no SD102. This text cannot change (SD405). A reference to a finished intent must stay in it (SD611 warned when the author wrote it). The locked text is each part of the body outside the amendment, history and live sections.

`check --all` prints one info line for each such reference whose target no longer exists, after the diagnostics: ``<path>:<line>: info: the locked text links `<target>`, which no longer exists; add an amendment that names `<target>` and points to <pointer>``. The pointer is the change if the target was in the folder of an intent: ``the change `<slug>` (finished in commit <short id> on <date>)``, or "closed in" for a closed change. The commit is the newest commit that [`log`](commands.md#log) gives for the folder.

`check --all` and `check --json` read the history only when such a link exists. A dead link can name a change in a folder of the `intent` layer. For each such folder, `check` runs one `git log` over the deleted `intent.md` files. Then, for each deleted change that a dead link names, it runs one `git diff-tree` and one read of the parent `intent.md`. It reads no other change.

The history can have no such commit (a shallow clone, or a deletion that is not committed yet). Then the pointer is ``the change `<slug>` (`spec-dna log` names its commit)``. For another target, the pointer is "the new place of the text, or the reason for its removal".

The line is not a diagnostic. It has no code and no severity, it is not in the counts, and it does not change the exit code. An absent anchor in a link of the locked text stays SD602. `check --json` always has the field `locked_links`, a list of `{path, line, target, pointer, commit}`. `commit` is the full id of the commit that the pointer names, or `null`.

An amendment section of the same decision (`amendment-sections`, with its sub-sections) clears the line when it names the target. A code span, or a word of prose with a `/`, on a line of the section must equal one of these:

- the target as written, with no `#` fragment
- the id or the path of the place that is gone, from the root of the documents or of the repository, with or without `.md`

For a target in the folder of a change, the slug of the change in a code span also clears the line. A cleared link is not in `locked_links`. A link to the dead target in the amendment still gives SD102, because that text can change.

The front matter is not locked, so a broken `supersedes` or `depends-on` still gives SD101. The same reference in one of these sections still gives SD101 or SD102, because the author can change that text. A decision that is not accepted has no locked text.

## Code citations

SD606 and SD607 use the code citations of a document ([ADR 0001](adr/0001-information-model.md), amendment "code citations"). `context <code path>` uses the same citations. A document cites code in these ways:

- A link to a file that is not a document. The text of the link is not a second citation.
- A path in an inline code span or in prose, with an optional location: `src/loans.py`, `src/loans.py:42`, `src/loans.py#L3-L9`. A path is relative to the repository root or to the document. A file name or a path tail that only one file has also resolves, for example `loans.py`.
- A distinctive identifier in an inline code span:
  - a name with an inner `_` (`max_loans`);
  - a name with a lowercase letter before an uppercase letter (`loanBook`);
  - a called name with 4 characters or more (`renew()`).

  Words such as `status` or `HTTP` are not identifier citations. The tool also excludes a short list of common call names (`read()`, `main()`) and product names (`GitHub`, `macOS`).

An identifier matches a file if it occurs in the file as a whole word, even in a comment or a string. A citation that still resolves after the change, such as a file name after a move, gives no SD606.

The locked text of an accepted decision cannot change (SD405). If this text cites a removed path or identifier, an amendment section of the decision clears SD606 and SD607 for that decision. The amendment section must cite new code. New code is a path that the head tree has (the rename target, if git found one), or an identifier that the code has. The base text of the decision does not cite it. A citation of removed code in the amendment section itself still gives a warning, because that text can change.

The rule `drift` sets the severity of SD606 and SD607 (`warning` in `standard`), or disables them. Only current documents give SD606 and SD607. These documents can cite code that does not exist:

- a superseded, retired or closed document
- an incident
- a research document
- a roadmap
- a list of questions
- a spec and a plan

Next: [Glossary](glossary.md).
