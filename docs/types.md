# Document types

This page gives the 16 document types of spec-dna. It lists the purpose, the statuses, the required sections, the budgets and the use in `context` of each type. Read it when you write a document or choose a type.

[ADR 0001](adr/0001-information-model.md) defines the first 6 types of version 0.1.0. Version 0.2.0 adds more, and version 0.6.0 renames and merges some of them (see [Types of 0.5](#types-of-05)). Each type has a default template: `spec-dna new <type> [<id>]` writes a document from it. [Templates](#templates) lists them all.

| Type | Purpose | Statuses | Required sections | Budget (soft, hard) | In `context` |
| --- | --- | --- | --- | --- | --- |
| `product` | What the product is, and for whom | none | none | 8,000, 16,000 | first, for its `applies-to` |
| `system` | The parts of the system and how they work together | none | none | 8,000, 16,000 | first, for its `applies-to` |
| `terms` | The terms of the project: term, meaning and forbidden synonyms | none | none | 10,000, 20,000 | first, for its `applies-to` |
| `roadmap` | Work that the project plans and does not do yet | none | none | 8,000, 16,000 | counted only (`on-request` layer) |
| `questions` | Open questions | none | none | 8,000, 16,000 | counted only (`on-request` layer) |
| `rule` | Project-wide rules with stable ids and an `applies-to` scope | draft, active, deprecated, superseded, retired (status moves forward only) | `Rules` | 3,000, 6,000 | first, for a scope that matches |
| `requirements` | The behavior and constraints of one capability | as `rule` | none | 10,000, 20,000 | yes |
| `interface` | An interface, or a pointer to its schema | as `rule` | none | 10,000, 20,000 | yes |
| `decision` | The reason for a choice (MADR minimal) | proposed, accepted, superseded, rejected | `Decision Outcome` or `Decision` | 7,000, 14,000 | summary of a linked decision |
| `procedure` | Conventions and operational procedures | as `rule` | none | 14,000, 28,000 | for its `applies-to` |
| `incident` | What happened, why, and the knowledge it involves | none | `Summary` and `Root cause` | 6,000, 12,000 | counted only (`on-request` layer) |
| `research` | Research, data and other material that agents seldom read | none | none | none | counted only, unless a target names it |
| `intent` | The request for one change | draft, accepted, closed | `Intent`, `Problem` or `Summary` | 6,000, 12,000 | counted only (`on-request` layer) |
| `spec` | The delta that one change makes to the requirements | draft, approved | `Delta` | 10,000, 20,000 | counted only (`on-request` layer) |
| `plan` | The files and the order of one change | draft, approved | `Files` | none | counted only (`on-request` layer) |
| `summary` | The short text of one area of the requirements, with the pins of the documents below it | none | none | 3,000, 6,000 | in the tier `summary`, for the areas that the request reaches ([the summary of a source file](commands.md#the-summary-of-a-source-file-4-rules)) |

A root can change the required sections (`required-sections`) and the budgets (`[budgets.<type>]`). [config.md](config.md) gives the keys.

The types `intent`, `spec` and `plan` are the documents of one change. Their files are `intent/<slug>/intent.md`, `intent/<slug>/spec.md` and `intent/<slug>/plan.md`.

## Types of 0.5

Version 0.6.0 renames and merges the types of 0.5. It accepts no old name as input. A type name of 0.5 in `spec-dna.toml` is an error (exit code 3), and in a front matter it gives SD303. The message names the new type.

The name `spec` is also a type of 0.6, so a message cannot tell the 0.5 `spec` from the new one. Use `requirements` for the type that was `spec`. A `spec` document outside the `intent` layer gives SD303, and its message names `requirements` ([Place gives the type](#place-gives-the-type)).

| 0.5 type | 0.6 type | Note |
| --- | --- | --- |
| `spec` | `requirements` | |
| `contract` | `interface` | |
| `invariant` | `rule` | The tier label of `context` is `rule` |
| `guide`, `runbook` | `procedure` | A runbook had the required section `Steps`. Set `required-sections = { procedure = ["Steps"] }` to keep it |
| `note`, `reference` | `research` | The behavior of `reference` stays: it has no budget, and `context` never serves it. SD202 reports its deletion, unless the document has `was-type: note` |
| `change` | `intent` | The statuses are draft, accepted and closed. Use `draft` for `proposed`, and `closed` for `rejected`. A finished change (`done`) is a `research` document |

## Place gives the type

In a mixed root, a document gets its type from this list. The first rule that gives a type wins:

1. The `type` field of its front matter. Only a mixed root lets the front matter set the type. In a root of one type, the root gives the type, and a different `type` field gives SD303.
2. A top file of a layer, named by its type: `terms.md` has the type `terms`. The layer lists it in `files`.
3. The folder of a layer that has one type: each document under `rules/` has the type `rule`. A subfolder, such as an area of `requirements/`, does not change the type.
4. The file name, in the folder of a layer that has more types: `intent/<slug>/intent.md`, `spec.md` and `plan.md` have the types `intent`, `spec` and `plan`.
5. `default-type` of the root.

`spec-dna mv` of a whole document into a mixed root removes the `type` line that the new place makes redundant. It also names a change of the type ([mv](commands.md#mv)).

If no rule gives a type, the document gives SD303. A mixed root has no `default-type` unless the file sets it. Thus `type:` is optional in a new corpus, wherever the place gives the type.

The layer of a document is the first layer in the file whose `paths` match it. If no layer matches, it is the layer that has the type of the document. A `paths` match does not give a type.

The types `intent`, `spec` and `plan` are valid only as `<dir>/<slug>/<type>.md`. `<dir>` is the folder of the layer that has the type (`intent` by default). A document of one of these types at another place gives SD303. For a `spec`, the message says that the 0.5 type `spec` is the 0.6 type `requirements`. The document can need `type: requirements`.

These 3 types are also not valid as `type` or `default-type` of a root. That is an error (exit code 3).

A document of a type that no layer has gives SD303. The message says to run `spec-dna layer add`. A project with no `[layers]` table has the [default graph](config.md#default-graph) without the layer `summaries`, so each type but `summary` has a layer. For `summary`, the message says to run `spec-dna layer add summaries`.

The default graph gives these places. The folder is the name of the layer, unless the layer sets `dir`.

| Type | Place | First status |
| --- | --- | --- |
| `product`, `system`, `terms`, `roadmap`, `questions` | The top file `<type>.md` | none |
| `rule` | `rules/` | draft |
| `requirements` | `requirements/<area>/` | draft |
| `interface` | `interfaces/` | draft |
| `decision` | `decisions/` | proposed |
| `procedure` | `procedures/` | draft |
| `incident` | `incidents/` | none |
| `research` | `research/` | none |
| `intent`, `spec`, `plan` | `intent/<slug>/<type>.md` | draft |
| `summary` | `summaries/<area>.md` | none |

## Statuses

`draft` is the state of a document that waits for approval. The types `rule`, `requirements`, `interface`, `procedure` and `intent` have no `proposed` status. `proposed` belongs to a decision, which a person accepts or rejects. When a document of another type has the status `proposed`, `check` gives SD304 and names `draft`. A root that uses `proposed` for its requirements can map it: `status-map = { proposed = "draft" }`.

A change ends with `finish`, which deletes its intent folder: an accepted change after its work, and a closed change at once. A folder that a pull request deletes with an unapplied delta gives SD915.

### A document in force

A document is in force when its layer has `keep = "forever"` and it has one of these statuses, after `status-map`:

- a `decision`: `accepted`;
- a `rule`, `requirements`, `interface` or `procedure`: `active` or `deprecated`.

A document in force and each of its requirements end only in the way of the type:

| What ends | Its way |
| --- | --- |
| A `decision` | The status `superseded`, with an `accepted` decision that names it in `supersedes`, or that ends a [chain of replacements](diagnostics.md#a-chain-of-replacements) from it. That decision is in a layer with `keep = "forever"`: an intent is no successor |
| A requirement of a `rule`, `requirements` or `interface` document | A `REMOVE` line in the `Delta` of an `approved` spec, of a change that is not `closed`. The line is in the approved text, and it clears the requirement that it names in the base, when it has the hash of that requirement. A line that the branch adds after the approval does not count. With `approval = "branch"`, an approval commit of an approver before the first commit that removes the requirement counts too ([SD205](diagnostics.md#ids-and-keys-sd201-to-sd205)). As an alternative, a move with `spec-dna mv <id>#<key>` to a document in force of the same type. The moved text must keep its text, with the links compared without their destinations. For an `interface`, the layer `intent` must list `interfaces` in `moves-to`, or SD914 reports the line |
| A `rule`, `requirements` or `interface` document with no requirement left, and a `procedure` | The status `retired`, or `superseded` with a successor that is in force |

- With `[change] policy = "none"`, a project has no delta. A requirement can then leave with no line. A document can then get its end status while it still has requirements.
- A deletion is never a way. SD202 reports it.
- `spec-dna mv` of a requirement into a new document gives the new document the type of the source. A move into a document of another type is no way.
- A document in force changes its type only from `procedure` to `rule`, `requirements` or `interface`, and from `requirements` to `rule` or `interface`, with `spec-dna mv <doc> --type <type>` or a change by hand with the same result ([SD205](diagnostics.md#a-type-change-that-sd205-accepts)). A `rule`, an `interface` and a `decision` keep their type. For another type, write the new document and end the old one in its way.

For another end, `check` gives [SD205](diagnostics.md#ids-and-keys-sd201-to-sd205), or the code of a status that is not valid (SD304, SD401 or SD402).

## Links between types

The layer graph gives the direction of each link. A document must not link a document of a less stable layer, unless that layer lists it in `linked-from` (SD901). [config.md](config.md#default-graph) gives the default graph. An incident links the requirement, the rule, the decision or the procedure that it involves (SD609).

A permanent document does not link an intent. `finish` deletes the intent folder, so a link to it breaks (SD101, SD102). For a decision, this is a problem that the author cannot fix later: the text of an accepted decision is locked, with its [links](diagnostics.md#the-links-of-a-locked-text) (SD405).

Thus an accepted decision that links an intent in its locked text or in `depends-on` gets SD611, a warning. To fix it, link the decision from the intent instead. A link in an amendment section, a history section or a live section can change, so SD611 does not report it. In such a section, name the intent as plain text, not as a link. A link there gives SD901, and `finish` stops on it.

## Rule

A rule states what every change in its scope keeps, such as "the system stores amounts in minor units". Its rules are requirements: list items with a bold slug key. Their ids (`<doc-id>#<key>`) are stable, and tests can cover them.

`applies-to` sets the scope: path globs or namespaces. A rule without `applies-to` applies to the whole repository. `context` first serves the requirement sections of each rule whose scope matches, before the entry documents. Keep each rule document short, because its budget is small.

## Procedure

A procedure tells how to do a task: when to use it, the steps, how to verify the result, and how to undo it. It is normative. `context` serves it when its `applies-to` matches, and when it cites the code of the request. The template `procedure` has the sections `Purpose` and `Steps`. A root can require `Steps` with `required-sections = { procedure = ["Steps"] }`.

## Incident

An incident records an event: a summary, a timeline, the root cause, links, and follow-up actions. It must link the requirements, rules, decisions or procedures that it involves, with `[[<id>]]` or a Markdown link. An incident without such a link gives SD609, a warning. An incident describes the past. Thus it gives no drift warning, and `context` only counts it, unless a target names it.

## Research

A research document holds research, data, transcripts or other material that agents seldom read. It has no budget and no status. `context` never serves it, unless a target names it. It counts the research documents that a request reaches, in one line. `show` reads it.

Use it for large material that agents read only on request. `spec-dna history` moves the history sections of a document into a research document.

## Summary

A summary is the short text of one area. The path gives the area: `summaries/<area>.md` is the summary of the folder `<area>` under the folder of each source layer.

With no key `rolls-up`, the only source layer is the layer `requirements`. Thus `summaries/valves.md` is the summary of `requirements/valves/`, and `summaries/valves/drives.md` is the summary of `requirements/valves/drives/`. A folder of any depth is an area. Thus a split area gets a deeper summary, and the number of levels follows the folders. [The source layers](#the-source-layers) says how the key `rolls-up` adds more layers.

A summary has no status, no required section and no requirement key. It is not normative. Its budget is 3,000 and 6,000 characters, as for a `rule`. `[budgets.summary]` changes it.

The layer `summaries` and the type are new in 0.8.0. A project with no `[layers]` table does not have the layer. `spec-dna layer add summaries` adds it ([config.md](config.md#default-graph)). `spec-dna new summary <area>` writes the file with the pins of the area. An area with no folder in a source layer gives exit code 2, and `check` gives SD644 for such a path.

### The field `applies-to` of a summary

A summary can have the field `applies-to`: a list of path globs or paths. `spec-dna context --path <file>` serves the summary of each file that the list matches, and the roll-up documents above it ([the summary of a source file](commands.md#the-summary-of-a-source-file-4-rules), rule 1). A glob matches the whole path: `**` is any number of folders, and `*` is a part of one name. A plain value is a file, or a folder and all files below it. `check` gives SD648 for an entry that matches no tracked file ([SD648](diagnostics.md#roll-up-sd641-to-sd649)).

### The field `rests-on` and its pins

A summary stores one pin for each item that it rests on, in the front matter field `rests-on`. A `system` or `product` document that has the field is a roll-up document too: it is the top of the chain. The chain is: the requirements, the summaries of the areas (one level for each depth of the folders), `system`, then `product`.

```md
---
rests-on:
  - requirements/valves/closing#close-on-timeout@3f2a9c1b7e0d4a11
  - requirements/valves/closing#max-angle@0b7e2d91c4a5f310
  - summaries/valves/drives@9a1c44e0d2b7f6a3
---

# Valves

A valve closes 30 seconds after its sensor stops. It never opens more than 80 degrees. The drives of the valves have their own summary.
```

A pin has the form `<doc-id>#<key>@<16 hex>` for a requirement, and `<doc-id>@<16 hex>` for a document. The hash depends on the item:

- For a requirement, it is the hash that `spec-dna show` prints.
- For a summary, a `system` document and a `product` document, it is the hash of the locked text of the first comparison of SD405. This text is without link destinations, without the front matter and without the amendment, history and live sections.
- For a decision and a research document, it is the hash of the text in force ([The source layers](#the-source-layers)).

`show` prints the hash of a section and of a requirement, not the hash of a whole document, and no command prints that one. Thus a person never writes a pin by hand: `spec-dna refresh <id>` writes each pin with its hash.

The front matter is not in the body. Thus a new pin never makes a summary stale, and a refresh never changes the hash that the level above pins.

A pin resolves as a reference does, through each of these:

- the alias of a moved document
- the alias of a moved key
- the alias of a split section
- a legacy id

An alias that names more than one document is ambiguous, and SD643 reports it. `spec-dna refresh` writes the canonical id.

The frontier of a document is the set of items that it must pin:

- A summary of the area `a`: each item of the source layers under the folder of `a` ([The source layers](#the-source-layers) lists the items). If an item is under a sub-area that has a summary, the item is the summary of the highest such sub-area, and not the item.
- A `system` document with `rests-on`: the same rule over the whole of each source layer.
- A `product` document with `rests-on`: each `system` document with `rests-on`. With none, the frontier of the source layers.

An active requirement is a requirement of a document with the status `active`, as SD608 reads it. A pin must name an item of the frontier. The frontier holds only items below the document. Thus a pin to a document of the same or a higher level gives SD643, and no cycle can pass `check`.

`check` compares the pins with the frontier and the current hashes ([SD641 to SD649](diagnostics.md#roll-up-sd641-to-sd649)). `spec-dna refresh` writes the pins ([commands.md](commands.md#refresh)). The gate checks the pins, never the meaning: a summary with a wrong text and current pins passes. A `system` or `product` document starts with `rests-on: []` in its front matter, and `spec-dna refresh system` writes the pins. A document with no `rests-on` is not a roll-up document, and a 0.7.1 tree has none.

### A summary with no pin

A summary can have no pin because the frontier of its area is empty. An example is an area whose requirements are all drafts: a draft is no item, so `refresh` writes no pin. `context` then serves an empty summary. SD649 gives a warning for it, and its message names one of these reasons:

- Each requirement under the summary is a draft (or each document, where a document of the area has another type).
- No document under it has an item to pin, and the message names their statuses.
- No document of a source layer is in its area.

The message names 2 ways to remove the warning:

- Make a requirement of the area active, then run `spec-dna refresh <id>`.
- Disable SD649 for the project: write `SD649 = "off"` under `[rules]` in `spec-dna.toml` ([config.md](config.md#keys), the key `rules`). A rule applies to the whole project, and no key or field disables SD649 for one summary.

Do not delete the summary: in a layer with `keep = "forever"`, a deleted document gives SD202.

A source document at the root of its layer is in no area. An example is `docs/interfaces/http.md`, where `docs/interfaces` is a layer that `rolls-up` names. The root area has no summary, so no summary has the document in its frontier, also when `rolls-up` names the layer. A summary of an area has an empty frontier then. SD649 names the file, and SD646 names the move.

To correct this, move the source into a folder of the area, for example `spec-dna mv docs/interfaces/http.md docs/interfaces/valves/http.md`. The frontier of the summary of the area `valves` then holds the document, and SD642 asks for a pin. Edit the text of the summary, then run `spec-dna refresh <id>`.

A `system` document pins a root source, but it does not clear the summary. Write `rests-on: []` in the front matter of `system`, then run `spec-dna refresh system`. The frontier of `system` is the whole of each source layer, so `system` pins the root source. The summary of the area stays empty, and `system` pins it, so SD646 replaces SD649. Both are warnings.

Take a summary with no pin whose area has a folder:

- If the frontier has an item, SD642 names the item.
- If the frontier is empty and another roll-up document pins the summary, SD646 names that document.
- If the frontier is empty and no roll-up document pins the summary, SD649 names the reason.

Thus such a summary has one of the 3 codes. Two cases have none of them ([diagnostics.md](diagnostics.md#roll-up-sd641-to-sd649)):

- A pin of another document to the summary is stale or not valid. That document then has SD641 or SD643, and the summary gets no diagnostic.
- A summary with no area folder has SD644.

### The source layers

The key `rolls-up` of the layer of the summaries names the source layers ([config.md](config.md#the-key-rolls-up)). The items of the frontier depend on the type of the source document:

| Type of the source | Item | Pin | In the frontier when | A pin no longer holds |
| --- | --- | --- | --- | --- |
| `requirements`, `interface`, `rule` | each requirement | `<doc-id>#<key>@<hash>` | the document is `active` | SD641: its text changed, it was removed, it is not active, or it left the frontier |
| `decision` | the whole document | `<doc-id>@<hash>` | the status is `accepted` | SD641: the text in force changed, or the decision is no longer `accepted`. The message names the successor of a `superseded` decision |
| `research` | the whole document | `<doc-id>@<hash>` | always | SD647, a warning: the note changed, was removed or left the frontier |

An interface document gives its requirement keys, not one hash of the whole document. Thus a pin to it has the same form and the same comparison as a pin to a requirement. The message names the changed key, and an edit of a part with no key does not make the summary stale. An interface document with no key gives no item.

The text in force of a decision or a research document is its text without link destinations, outside the history and live sections. It is the text of the first comparison of SD405, plus the amendment sections. Thus a new amendment of an accepted decision makes its pin stale, and an edit of its live section `Status` does not.

Since 0.10.0, the link reader of `check` finds the link destinations that the hash leaves out. A pin that 0.9.3 wrote to a document is stale in 0.10.0, with no change of the text, when that text has a footnote definition, `](` in a code span or a code block, a reference definition in a block quote, or `\[a\](b)`. `spec-dna upgrade` does not change such a pin. Run `spec-dna check --all`, read each SD641 that names such a pin, and run `spec-dna refresh <id> --holds`.

A decision and a research document are items only when the layer of the summaries has the key `rolls-up` and names their layer. With no key, the frontier is the frontier of 0.8.0, also in a layer that has the type `decision` or `research`.

A research document can be in the frontier and have no pin. Then SD647 reports it, and SD642 does not: a note is no requirement. SD647 is a warning in `standard` and `strict`. `refresh` refuses a document that has SD647 and the text of the base, as it does for SD641. A summary can have no pin and an empty frontier. If another roll-up document pins such a summary, it gets SD646: the chain rests on nothing.

The target of a pin to a research document can be removed. Such a pin gives SD647 when the key `rolls-up` names the layer of the note, and one of these is true:

- The base tree has a research document at that id (`check` with a base).
- The layer of the id has only the type `research`.

With no key, or with a key that does not name that layer, it gives SD641, as in 0.8.0. With no base, a removed note of a layer that has other types gives SD641.

```md
---
rests-on:
  - decisions/storage/use-sqlite@7c1e04b9a2d35f86
  - decisions/storage/write-ahead-log@2b90d4e1c7a6f053
  - research/storage/write-load@e5a3c9017b4d2f68
---

# Storage

The service keeps its data in one SQLite file with a write-ahead log. The study of the write load found one writer at a time enough for 200 writes in a second.
```

The gate checks the pins, never the meaning. A summary of decisions with current pins can still describe a decision wrongly. A pin to a research note says that the author saw the note, not that the study holds.

A decision and a research document never make a roll-up document due at `finish`. The delta names requirements only. Their findings show in `check` while the change is in work. The reason is that the edit of a decision or a note is in the diff of the branch.

## Intent, spec and plan

An intent holds the request for one change. A spec holds the delta that the change makes to the requirements, and a plan holds the files and the order of the work. An intent has the statuses draft, accepted and closed. A spec and a plan have the statuses draft and approved. These documents describe work that is not done. Thus they give no drift warning (a plan names files that do not exist yet), and `context` only counts them, unless a target names them.

### Fields of an intent

An intent has these front matter fields, in addition to `status`. spec-dna reads them only in an `intent`. In another type, they have no meaning and give no diagnostic.

| Field | Value | Meaning |
| --- | --- | --- |
| `class` | `routine` or `higher-risk` | The class of the change ([Change classes](dev/0.6.0.md#change-classes)). No `class`, or an empty value, is `routine`. Another value, such as `small-fix`, gives SD302 and counts as `routine`. A small fix has no intent |
| `areas` | a list of area names | The areas that the change touches. The groups of `[groups]` use them |
| `from` | one id | The id of the incident that the change answers. It is a reference: SD101 reports an id that names no document, and SD901 checks its direction |
| `implements` | one id | The id of an accepted decision, or of a section of one, that holds the contract of the change. It is a reference as `from` is: SD101 reports an id that names no document or no section, and SD901 checks its direction. A value that is not a string gives SD302. An empty value is no field |

`implements` lifts SD917 for the rows `watch` and `size` of the class floor ([classify](commands.md#classify)). The field counts only when each of these is true:

- The id names a decision whose status is `accepted` in the base tree. A section of the decision counts when it exists.
- The intent of the head has the status `accepted`.
- The newest approval of the intent holds the same value. With `[change] approval = "branch"`, it is the newest approval commit of the branch that set the intent to `accepted`. If the branch did not set the status, it is the intent of the base tree. With `approval = "base"`, it is the intent of the base tree with the status `accepted`.

With no base, the field does not count. A field that counts lifts SD917 only when each row that applies is `watch` or `size`. It never lifts a row of 0.8.2 (`layer-delta`, `layer-diff` or `path`), it never changes the class for the acceptance, and it never lowers a class. When the field does not count, SD917 and `classify` name the cause ([SD917](diagnostics.md#checks-of-the-change-lifecycle)). To make a field count, write it in the intent, and approve the intent again ([The approval commit](guides/change.md#the-approval-commit)). No other check reads the field as a reference, because a decision is never in the folder of a change.

The templates `intent`, `prd` and `rfc` have `class: routine`, so `spec-dna new intent <slug>` writes it. A project template of an intent keeps its own front matter.

### Sections that carry list items

The parser keeps the list items of 10 sections for each document. The heading text must be the name of the section. The case and the heading level do not matter. A section ends at the next heading of any level.

The one exception is `Order`. It includes each heading of a lower level than its own (`###` under `##`). Such a heading groups tasks and is not a task. The section continues until a heading of its level or a higher level. A heading under `Order` that names another section (`### Open questions`) starts that section. The tasks under the next heading of a lower level are tasks of `Order` again.

The 2 sections of 0.8.0, `Invariants` and `Deviations`, follow another rule: only a heading of level 2 starts them. A heading of another level with such a name reads as an unnamed heading. Thus a plan of 0.7.1 with `### Deviations` under `Order` keeps its tasks.

| Section | Document | Items |
| --- | --- | --- |
| `Delta` | spec | One delta line each: `ADD <id>#<key>: <text>`, `CHANGE <id>#<key>@<hash>: <text>` or `REMOVE <id>#<key>@<hash>` |
| `Interfaces` | spec | `CHANGE <interface id>: <text>` for an interface that exists, `ADD <interface id>: <text>` for a new interface, or one item `none` ([the `none` rule](#the-none-rule)) |
| `Decisions` | spec | Links `[[decisions/<slug>]]` |
| `Concerns` | spec | A task list: `- [ ]` is open, `- [x]` is resolved. An item with no box gives SD925 |
| `Open questions` | spec | A task list, as `Concerns`: `- [ ]` is an open question, `- [x]` is resolved and ends with its resolution. A spec with an open question cannot be `approved` (SD922). An item with no box gives SD925 |
| `Files` | plan | An item is a path or a glob from the repository root, in a code span or as a plain path ([Files and paths](#files-and-paths)). A final `/` matches the folder and all files in it. Another item has no effect. The section can also have a paragraph ([A paragraph under `Files`](#a-paragraph-under-files)) |
| `Order` | plan | The tasks of the plan, in order, also the tasks under a heading of a lower level. A heading groups tasks and is not a task. A list item with a task box and a task id is a task ([Tasks of a plan](#tasks-of-a-plan)) |
| `Follow-ups` | incident | A task list: `- [ ]` is open, `- [x]` is done |
| `Invariants` | spec | One item each: `<doc-id>#<key>@<hash>` for a rule that the change must keep true, or one item `none` ([Invariants](#invariants)) |
| `Deviations` | plan | One item each: `<id> (<kind>): <text>` for a difference between the work and the plan or the spec ([Deviations](#deviations)) |

Each item has its text, its line, and its byte range in the file. The range starts at the list marker and ends after the last line of the item, with its nested list. Thus a command can edit an item by its byte range. It keeps the line ends (LF or CRLF), a byte order mark and the final newline. Only the top-level items of a section count. A nested list belongs to its item.

A delta line is one list item with one paragraph and no nested list. The key is a slug. The hash is 16 hexadecimal digits, as `show` prints them. A line can wrap. Each key has one line in the delta. An item in another form is an invalid line: the parser keeps it with its reason, and a check reports it later (SD914).

A requirement also has the byte range of its sentence. The sentence is the text after the bold key and its colon. It has no markers `aliases`, `verified-by` and `proof-owed` at its end, and no space at its start or at its end. The hash of a requirement is the hash of this text. [The marker `proof-owed`](#the-marker-proof-owed) is the one that 0.8.0 adds.

### Invariants

The section `Invariants` of a spec lists the rules that the change must keep true. It is on only with `[change] invariants = true` ([config.md](config.md#the-acceptance-record)). Without the key, a section with this name is plain text, and no check reads it. With the key, `spec-dna new spec` writes the section with the item `none`.

An item is `<doc-id>#<key>@<hash>`. The id and the key name a requirement of a document of the type `rule`. The hash is the hash that `spec-dna show <doc-id>#<key>` prints. The item `none` says that no rule applies. It stands alone. A change with no spec declares no invariant.

- SD936 reports an item with one of these faults:
  - It has another form.
  - It names no requirement.
  - It names a requirement outside a `rule` document.
  - It names a rule that the delta of the same spec adds or removes. Such a rule cannot stay true across the change, and an added rule has no hash to pin.
- SD937 reports a hash that is not the hash of the rule now. The delta of the same spec can have a `CHANGE` line for the rule. Then the hash of the item must be the hash of that line, not the hash of the rule now. The line pins the old text. After `finish` the rule has the new text.
- The record has one `[[invariant]]` entry for each item, with `id` equal to the item, and `answer` `held`, `not-affected` or `violated`. The last 2 answers need a `reason`. SD938 reports an item with no answer. An answer `violated` makes the result `rejected`.
- A spec that a commit added when `spec-dna.toml` pinned a version before 0.8.0 keeps its section as plain text.

```md
## Invariants

- rules/safety#valve-closed-on-fault@a1b2c3d4e5f60718
```

### Deviations

The section `Deviations` of a plan lists each difference between the work and the plan or the spec. The builder adds one item for each deviation, in the commit of the work. The edit changes the plan after its approval, as the tick of a box does, and SD910 gives no finding for it. The section needs no key: the record holds the deviations, so they are on where the acceptance is on.

An item is `- <id> (<kind>): <text>`. The id is unique in the section: it has letters, digits, `-` and `_`. Give each item its own id, for example `d1` and `d2`. An id needs no relation to a task, and a task with 2 deviations has 2 items, for example `t3-a` and `t3-b`.

The kind is `plan` (the files, the tasks, the order or the approach) or `spec` (the behavior differs from a requirement or a delta line). A `spec` item names a way to fix the difference, in one of 2 forms:

- `Delta: <verb> <doc-id>#<key>` names a line of the delta of the spec.
- `Follow-up: <slug>` names a change folder of the tree.

A `plan` item needs neither.

- SD939 reports an item of another form, a kind outside `plan` and `spec`, and a repeated id.
- SD940 reports a `spec` item that names no line of the delta and no change folder.
- The acceptor copies each item into the record as `[[deviation]]` (`id`, `kind`, `text`, `verdict`), and the verdict is `accepted` or `rejected`. SD938 reports an item with no entry, or with another text. After `finish`, the record is the only carrier of the deviations. A verdict `rejected` makes the result `rejected`.
- `finish` prints each deviation ([commands.md](commands.md#finish)). In 0.8.0 the merge of the pull request acknowledges them.
- A plan that a commit added when `spec-dna.toml` pinned a version before 0.8.0 keeps its section as plain text.

```md
## Deviations

- d1 (plan): The timeout check moved to `src/sensors.rs`, because the sensor owns the timer.
- d2 (spec): The valve closes after 2 failed reads, not 1. Delta: CHANGE requirements/valves/closing#sensor-timeout
```

The parser keeps the items of both sections for each document, so `PARSER_VERSION` is 18.

### The marker `proof-owed`

A requirement can end with the marker `<!-- proof-owed: <reason> -->`. It records a proof debt: the requirement has no test or record yet, and the author says why. The reason is one word of a closed list:

| Reason | Use it when |
| --- | --- |
| `manual` | A person must look |
| `environment` | CI has no such device, account or data |
| `external` | A third party must act |
| `pending` | The test is not written yet |

```md
- **sensor-timeout**: When a moisture sensor times out, the controller SHALL close the valve of its bed. <!-- proof-owed: environment -->
```

- The marker can stand next to the markers `aliases` and `verified-by`, in any order. Write it at the end of the requirement.
- The parser reads each of the 3 markers anywhere in the sentence. It removes the marker from the text and the hash. Only a marker at the end is outside the sentence range that `show` gives. A marker in a code span is text, and it is no `proof-owed` marker.
- The parser reads the first `proof-owed` marker of a requirement. A `CHANGE` line of a delta that has a `proof-owed` marker replaces the old marker of the requirement. A line with no such marker keeps it.
- The hash of the requirement does not cover the marker. Thus a marker gives no SD914 and no SD921, and `PARSER_VERSION` is 17.
- A debt is no proof. A requirement with a debt and no evidence gives SD618 in place of SD608. A reason that is not in the list, or a marker on a requirement that has evidence, gives SD619. `finish` still needs evidence for a requirement that the change adds or changes (SD916). [Proof levels and the proof debt](config.md#proof-levels-and-the-proof-debt) and [Diagnostics](diagnostics.md#proof-levels-and-the-proof-debt-sd618-to-sd620) give the rules.

### Tasks of a plan

The `Order` section of a plan holds a task list. A task is one top-level list item with a task box and a task id:

```md
- [ ] t1: Add the timer to the valve loop. Files: `src/valve.py`, `tests/`. Verify: `cargo test valve`.
- [x] t2: Write the sensor driver. Files: `src/sensor.py`. Verify: run the driver on the bench. Hours: 1-2.
- [x] t3: Add a second timer. Files: `src/valve.py`. Verify: `cargo test valve`. Hours: 2. Actual: 3. Skip: the first timer is enough.
```

- The box `[ ]` is an open task. The box `[x]` (or `[X]`) is a done task. A task with a reason in `Skip:` is a skipped task, whatever its box.
- The id is a letter or a digit, then letters, digits, `_` or `-`. The colon follows the id, and then a space or the end of the line. The id is stable: do not renumber the tasks of a started change. The id is case-sensitive.
- The text is what follows the colon, up to the first label. spec-dna joins the lines of the item into one line. It removes one final `.`.
- `Files:`, `Verify:`, `Hours:`, `Actual:`, `Skip:` and `By:` are labels. They are optional, they are case-sensitive, and each follows a space or the start of the line. A code span (`` ` ``) cannot hold a label. A label ends at the next label, so the order of the labels does not matter. The first label of each kind counts.
- The files of a task are the entries after `Files:`. Then spec-dna removes one final `.` or `;` of the text, and the parentheses that wrap it. An entry is a part of the text up to a comma that is not in a code span and not in a link (`[text](destination)`). An entry gives its code spans, or, if it has no code span, its text if the text is a plain path. They are paths or globs from the repository root.
- The `Verify:` text is a check: a sentence or a command in a code span. An empty text counts as no text.
- The value of `Hours:` is the estimate of the task, as `<n>` or as a range `<a>-<b>` with `a` not above `b`. A number has up to 4 digits, up to 2 decimals after a `.`, and an optional `h`. Spaces or tabs can be around the `-`. `finish` adds the estimates of the tasks that are not skipped, and prints the line `Hours: <estimate>` ([commands.md](commands.md#finish)). Another value is invalid: `finish` gives a note and no total. A plan has no other source of hours: the section `Hours` is plain text, and nothing reads it.
- The value of `Actual:` is the real hours of the task, in the number form of `Hours:`. A range is not valid. `Hours:` stays the estimate: the 2 values count apart. Write `Actual:` when the task is done.
- `finish` adds the `Actual:` values of each task that is not a duplicate, also of a skipped task, because its time was spent. It prints `Hours: <estimate>, actual <n>`, or `Hours: actual <n>` if no task has an estimate. A value that is not a number gives a note and no actual total. A done task with no `Actual:` gives a note too, if another task has one.
- The text of `Skip:` is the reason why the task is not needed, for example after a spike. A task with a reason is skipped: it is closed, and `next`, `status` and the counts treat it as closed. `finish` leaves its hours out. Write `- [x]` for a skipped task. A `Skip:` with no reason does not skip the task, and SD923 reports it.
- The label `By: person` marks a task of a person: an agent does not tick it. A task is also a task of a person if the text before the first label is `Review by the owner` (ASCII case, a final period allowed). `write-plan` writes this title since 0.7.1, so an old plan needs no edit.
- `next` and `status` end the line of such an open task with `[person]` in place of a skill ([next](commands.md#next)). Any text after `By:` marks the task. SD923 accepts the task as before. Example: `- [ ] t5: Review by the owner. Files: none. Verify: the owner reviewed the code of the pull request. By: person. Hours: 1.`
- The text of `Files:` is `none` when its first word is `none`, followed by `:`, `.` or the end of the text ([the `none` rule](#the-none-rule)). Such a task lists no path.
- An `approved` plan gives SD923 for a task with one of these faults:
  - no `Files:` or no `Verify:`
  - a glob or a folder in `Files:`
  - a `Skip:` that has no reason
- A skipped task still needs `Files:` and `Verify:`. An `approved` plan gives SD924 for a task with more than `[change] max-task-files` paths (default 3). A `draft` plan gives neither SD923 nor SD924 ([diagnostics.md](diagnostics.md#checks-of-the-change-lifecycle)).
- A list item of `Order` with no task box, or with no id of this form, is not a task. It is not an error. A nested list belongs to its task, and its items are not tasks.
- If an earlier task of the plan has the same id, the later task is a duplicate. The first task with an id counts. A duplicate is never the next task, and it gives no diagnostic.

The next task is the first task, in the order of the file, that is not closed and is not a duplicate. Not closed means not done and not skipped. The commands `status` and `next` read the boxes and name it ([commands.md](commands.md#next)).

A task closes with `finish` when its text, the part before the first label, names `spec-dna finish <slug>` with the slug of its change. The slug ends the text, or a character follows that is not a letter, a digit, `-` or `_`. A code span counts.

Only `finish` can do such a task. Thus `next`, `status` and step 0 of `finish` treat an open task of this kind as closed. A done or skipped task of this kind stays done or skipped.

A task whose text names `spec-dna finish` with no slug, or with another slug, is a task of real work. `finish` stops at step 0 and gives a hint. A task of a person, such as the review by the owner, is not a task for `finish`. It stays open until a person ticks it.

### Files and paths

A `Files` item of a plan, and an entry of the label `Files:` of a task, gives paths and globs. A code span is the first choice. Each code span of a `Files` item is a path or a glob of the scope, also in the record and in the brief. Thus the `Files` item `` `package.json`, `pnpm-workspace.yaml`: the workspace `` gives 2 paths.

Write each path in a code span, as `` `src/valve.py` ``. Write no other word in a code span of a `Files` item. Write a package, a module or a symbol as plain text.

An item that has no code span, or an entry that has none, is a plain path if it follows these rules:

- The text is one token: it has no white space. A link `[text](destination)` gives its text. A destination is not read.
- Before this check, spec-dna removes the white space at the ends of the text. It also removes one final `.`, `,`, `:` or `;` (a mark of the sentence), and the parentheses that wrap the text.
- The token has a `/`, a `.` or a `*`, and a letter, a digit or a `*`. Thus `src/dose.py`, `tests/*.py`, `README.md` and `docs/` are plain paths. `Makefile`, `LICENSE` and `none` are words, and not paths: write a file with no `/` and no `.` in a code span.
- The token has no backtick, no `<`, no `>`, no `"`, no `|`, no `{{` and no `://`. A URL, a tag and a template placeholder are not paths.
- `src/a.py and src/b.py`, `no code here` and `src/a.py: the main file` are prose, and they are not paths. An item or an entry that is not a path has no effect. A code span that holds a template placeholder (`` `{{path}}` ``) is not a path either.

The rules are about the form only. A token such as `n/a` or `**src/a.py**` passes them, and it is then a pattern that matches no file. Write a path in a code span if it has a form that these rules do not take.

A plain path has the same meaning as the same text in a code span. A final `/` matches the folder and all files in it.

A glob has `*` or `?`. `[` and `]` are plain characters in a path: `app/[id]/page.tsx` names that file, and the scope, SD910, SD913 and SD923 read it so. Write a path with `[` in a code span. An unbalanced `[` in a plain path stops the split of a `Files:` label at a comma.

The patterns of a plan are the paths of its section `Files`, then the `Files:` paths of its tasks of `Order`, with no repeat. Each reader of the scope uses this list: the checks SD905, SD910, SD911, SD913, SD915, SD916, SD917 and SD921, `finish`, `stats --sdlc`, `status` and `next`. A plan can list its paths only in its tasks.

A plan can state that the work edits no file. The `Files` section then has one item only, and it is a list item. The item starts with the word `none` in any case, such as `- none: research only`. The word ends at the first character that is not a letter or a digit, so `nonexistent` is not the word.

Such a plan lists no file when no task of `Order` has a path in `Files:`. In that case, the item is not a wrong item. `next` and `status` do not name it. The messages of SD913 and SD915 do not name it either. For a routine change, `next` and `status` then show `[x] the plan lists no files: the change edits no file` in place of the step of the files ([commands.md](commands.md#next)). A higher-risk change keeps the step of the files, because its spec has a delta.

### A paragraph under `Files`

The parser keeps the first paragraph of the section `Files` that is not in a list. A paragraph whose first word is `none` means the same as the list item `- none`. The word is `none` in any case. It must be followed by `:`, `.` or the end of the paragraph. So `None.` and `None: this change is research.` state "no files". `None of the old files stay.` is another paragraph.

Another paragraph gives no path. When the section has a paragraph and no list item, `next`, `status` and the messages of SD913 and SD915 say: "the section `Files` has a paragraph and no list item; write the paths as a list, or write `- none`". When the section has a list item, the list gives the paths, and the paragraph is only text.

Assume that the items of `Files` are not paths, and the plan lists no path in `Files` or in its tasks. Then `next` and `status` say so and show the first such item. The messages of SD913 and SD915 do the same ([diagnostics](diagnostics.md)). If the plan lists a path, they do not name an item, because the item is not the reason for the diagnostic.

### The `none` rule

One item can state "nothing" in the sections `Interfaces`, `Concerns` and `Open questions`. The section then has one item only, and the first word of the item is `none`, in any case. The word must be followed by `:`, `.` or the end of the text. The task box does not matter: `- none`, `- None.` and `- [ ] None.` state "nothing". `- None of the risks is open` does not, and a `none` item with other items is an item like the others.

A section that states "nothing" gives no SD925. It also gives no SD914 (`Interfaces`), no SD919 (`Concerns`) and no SD922 (`Open questions`). A list item under `Files` keeps the rule of 0.6.1. It states "no files" when it is the only item and its first word is `none`. The paragraph under `Files` uses the rule of this section.

## Templates

`spec-dna new <type> [<id>] [--template <name>]` writes a template at the place of its type. spec-dna embeds the templates below. A project can add its own in `[templates] dir` ([config.md](config.md#the-table-templates)). A file there with the name of an embedded template replaces it.

| Template | Type | Written by | Sections |
| --- | --- | --- | --- |
| `prd` | `intent` | `new intent <slug> --template prd` | Problem, Users, Goals, Non-goals, Success measures, Open questions |
| `rfc` | `intent` | `new intent <slug> --template rfc` | Summary, Motivation, Proposal, Alternatives, Unresolved |
| `intent` (default) | `intent` | `new intent <slug>` | Intent, Why now, Out of scope. The 3 intent templates have `class: routine` |
| `spec` (default) | `spec` | `new spec <slug>` | Delta, Interfaces, Decisions, Invariants (only with `[change] invariants`, the item `- none`), Concerns (the item `- [ ] {{An open concern.}}`), Open questions |
| `plan` (default) | `plan` | `new plan <slug>` | Files (the item `` `{{path}}` ``), Order (2 example tasks, each with `` Files: `{{path}}` ``), Risks, Proof |
| `madr` (default) | `decision` | `new decision <slug>` | Context and Problem Statement, Considered Options, Decision Outcome, Consequences, Status, Amendments |
| `post-mortem` (default) | `incident` | `new incident <slug>` | Summary, Timeline, Root cause, Links, Follow-ups (a task list), Eval |
| `runbook` | `procedure` | `new procedure <slug> --template runbook` | When to use, Steps, Verify, Rollback |
| `procedure` (default) | `procedure` | `new procedure <slug>` | Purpose, Steps |
| `product`, `system`, `terms`, `roadmap`, `questions` (default) | by name | `new <type>` | Writes `<root>/<type>.md`. `terms` has the table term, meaning and forbidden synonyms. The header cells `Term` and `Forbidden synonyms` (any order, any case) mark the table that SD904 reads. A cell of synonyms splits at `,` and `;`. The column `Meaning` is not read |
| `requirements`, `rule`, `interface`, `research` (default) | by name | `new <type> <id>` | One form for each type |
| `summary` (default) | `summary` | `new summary <area>` | The title and one placeholder. The front matter has `rests-on` with one pin for each item of the frontier of the area, sorted by id. A project template of the type gets the pins too. The area must be a folder under the folder of a source layer |

The `prd` and `rfc` templates satisfy the required section of an `intent`, because each has a `Problem` or a `Summary` heading. Each embedded template is under 700 bytes, and a test checks it.

The `Status` section of a decision is a live section: its text can change after the decision has the status `accepted` (`live-sections`, [config.md](config.md#sections-of-a-decision)). It comes before `Amendments`, because an amendment goes at the end of the file and must not be inside the live section. The `Amendments` section of the template is empty.

A project template is a Markdown file `<dir>/<name>.md`. Its front matter names its `type`. `new` stops with exit code 2 for an unknown name and for a template of another type.

`new` copies the template and writes the H1 from the id. For `intent`, `spec` and `plan`, the H1 is the placeholder `{{The title of the change.}}`. The reason: a slug is a short folder name, and no rule makes a title from it. SD306 reports it until the author writes the title. It sets the first status of the type.

`new` also removes `was-type`, and it removes `type` where the place gives the type. `check` reads no file of the folder as a document.

`spec-dna new <type> [<id>]` writes the template of a type at the place of its layer. [commands.md](commands.md#new) gives each place and the exit codes.

`spec-dna new` uses this root: `--root <dir>`, or the first root of that single type, or the first mixed root. It writes the `type:` line only where the place gives no type.

A placeholder of a template has the form `{{text}}`, such as `{{key}}` or `{{The cause.}}`. `check` reports each placeholder that remains in a document (SD306, an error). Thus a template cannot pass the gate before an author replaces each placeholder. `${{ ... }}` and `{{ ... }}` with spaces inside the braces (GitHub Actions and Jinja syntax) are not placeholders.

This is the template of a rule. It has no `type:` line, because the folder `rules/` gives the type. Where the place gives no type, `new` writes `type: rule`.

```md
---
status: draft
applies-to: ["**"]
---
# Water

## Rules

- **{{key}}**: The {{system}} SHALL {{rule that every change in the scope keeps}}.

## Rationale

{{Why the rule exists. Link the decision.}}
```

## Standard documents

A team can already know a document form, such as an ADR, a PRD or a runbook. The table gives the 0.6 form of each standard document. The first column is the name that a team uses.

| Standard document | 0.6 form | Note |
| --- | --- | --- |
| ADR (Nygard, MADR, Y-statement) | `decision` | `required-sections` maps the section names. A Y-statement has no heading for the outcome, so give it one |
| RFC, design proposal | `intent` with `--template rfc`, and `spec` for the design | The delta of the `spec` holds the requirements. A `decision` holds the reasons. `finish` deletes the RFC text |
| PRD | `intent` with `--template prd` | `finish` deletes the intent. Before `finish`, the author moves each goal that stays into `product` or `requirements` |
| Technical specification, design document | `spec` (one change) and `requirements` (the current truth) | |
| Software requirements specification (ISO/IEC/IEEE 29148) | `requirements` | One document for each capability, one folder for each area |
| User story | `intent` | Each acceptance criterion becomes an `ADD` line |
| Epic | An entry of `roadmap` that names its intents | One intent is one change, and `max-started` limits them |
| API reference, OpenAPI, AsyncAPI | `interface` that names the schema file | |
| Architecture overview, C4 levels 1 and 2 | `system` | Levels 3 and 4 stay in the code or in `research` |
| Product vision, strategy | `product` | |
| Glossary, controlled vocabulary | `terms` | |
| Roadmap | `roadmap` | |
| Open questions, risk register | `questions` | |
| Engineering standard, coding convention | `rule` (a testable rule) or `procedure` (a how-to) | |
| Non-functional requirement | `rule` if it applies to the whole project, `requirements` if it is local | |
| SLO, SLA | `rule`, or `requirements` if it is local | |
| Runbook, playbook | `procedure` with `--template runbook` | |
| Post-mortem, incident report | `incident` | Each incident adds an eval |
| Threat model | `research`, and each mitigation as a `rule` | |
| Test plan | The `Proof` section of a `plan`, and `covers:` tags | |
| Project-wide test strategy | `procedure` or `rule` | |
| BDD feature file | A test file with `covers:` tags | |
| Meeting notes, research notes | `research` | |
| How-to or tutorial (Diataxis) | `procedure` | An explanation page goes to `system` or `research` |
| Data model, database schema | `interface` that names the schema file | |
| arc42 | Split into `system`, `decision`, `terms` and `rule` | |
| Constitution of a spec framework | `rule` | |
| Change folder of a spec framework | The intent folder. A task list goes to the `Order` section of a `plan` | |
| Release notes, changelog | Outside spec-dna. `CHANGELOG.md` stays | |
| README, onboarding | Outside spec-dna, or `procedure` | |
| `AGENTS.md`, `CLAUDE.md`, skills | Outside spec-dna. `init` writes its adapter lines and skills | |
| `SECURITY.md` | Outside spec-dna | |

## Project types

`types` in `spec-dna.toml` lists the types of a project. A document of another type is an error (SD303), and `spec-dna new` does not accept it. If `types` is absent, the layers of the project give the types. `spec-dna init` writes no `types` list: question 2 writes the layers.
