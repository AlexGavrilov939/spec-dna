---
status: approved
---
# SD205 reports a document in force that ends with no way of its type: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [The design of 0.9.3](../../dev/0.9.3.md) gives the reasons (D149 to D154) and the rows of the routes.

Rule 1 (code): SD205, `in-force-ended`, group `ids`. The severity is `warning` in `lite` and `error` in `standard` and `strict`. A `[rules]` entry for the code or for the group `ids` overrides it, as for each code. The profile of a root sets the severity, and SD205 takes the stricter of 2 severities: that of the base document under the configuration of the base, and that of the head document under the configuration of the head.

Rule 2 (in force): a document is in force in a tree when its layer has `keep = "forever"` in the configuration of that tree. It is also a `decision` with the status `accepted`, or a `rule`, `requirements`, `interface` or `procedure` with the status `active` or `deprecated`, after `status-map`.

Rule 3 (the head document): `check` finds the document of the head by the id of the base document, else by one alias, as `transitions` does. When 2 documents hold the id, SD205 is silent only when SD201 is an error for each of them and the base has no such duplicate. Else the head document is a holder that has the id as its own id, first the file of the base, then one of the same type in force; else a holder of the same type in force; else the first holder in path order. With such a duplicate in the base, the file of the base that still holds the document in force with each of its requirements ends nothing. A requirement name that 2 documents hold as an alias counts as lost. An absent document gives SD202 and no SD205, except under rule 8.

Rule 4 (the ends): SD205 reports a document in force in the base whose head document is not in force, or that loses a requirement in case (c), with no way. (a) The document of the head has another type, or no valid type, or its file became a symbolic link: the file of the base was none. (b) It is in a layer that does not keep documents forever. (c) A requirement of the base document resolves, after the aliases, to no requirement of a document in force of the same type in the head. A requirement that resolves through an alias to another document counts only when its hash is the hash of the base. (d) The head document has a status that is not in force and is not a way. For a decision, the way is `superseded` with the successor of rule 5. For another type, it is `retired`, or `superseded` with a document in force that names it in `supersedes`. Case (d) includes an invalid status and no status. A way of case (d) does not lift case (c). One diagnostic names the requirements of one document. SD205 stays silent about a status that SD304, SD401 or SD402 reports as an error in the same run for the same document. A code that a rule sets to a warning or off does not silence SD205. For a document whose id 2 documents hold, only SD304 and SD402 silence SD205, because SD401 compares no states there. A defect of the base that one of these codes reports does not silence SD205. A requirement that leaves still gives SD205 beside such a code. SD205 does not apply case (c) to a document that SD202 reports. While SD202 is off in the base and in the head, a deletion gives no SD205. Where the base has SD202 as an error and the head has not, a deletion gives SD205. A file of the `intent` layer in the diff does not clear SD205, also not a `draft` intent.

Rule 5 (the way of a requirement): a `REMOVE` line of the section `Delta` names the requirement, after the aliases. The spec has the status `approved`, and the intent of its change is not `closed`. The approval is read where `[change] approval` says, and not from the text of the branch alone. With `approval = "base"`, the spec is `approved` in the base tree. With `approval = "branch"`, it is `approved` in the base tree, or an approval commit of an approver (ADR 0012) approves it before the work. With `approval = "branch"`, the base and the head both have it, and the approvers are those of the base. The `REMOVE` line is in the approved text of the spec: its text in the base tree, or, with `approval = "branch"`, its text at the approval commit. A line that the branch adds after the approval does not count. A `REMOVE` line counts only when its hash is the hash of the requirement in the base tree. A line with another hash does not count. A move with `spec-dna mv <id>#<key>` to a document of the same type keeps the alias, so case (c) does not apply to it. The way of a decision is the status `superseded` and an `accepted` decision, in a layer that keeps documents forever, that names it in `supersedes`. A type has no way: to replace a document with a document of another type, write the new document and end the old one in its way.

Rule 6 (`policy = "none"`): with `[change] policy = "none"` in the base and in the head, case (c) does not run. A project there has no delta, and SD921 does not run, so each requirement can already change. A document with requirements then ends with the status `retired`, or `superseded` with a successor, as a procedure does. Cases (a) and (b) run with each policy.

Rule 7 (`was-type`): SD202 reads `was-type: note` or `was-type: change` only on a base document whose type is `research`. The field on a document of another type lifts nothing. The meaning of SD202 in `docs/diagnostics.md` and the module text of `tests/sd202.rs` say so.

Rule 8 (the configuration): when `spec-dna.toml` differs from its text in the base and the pin is the same, the base as its own configuration reads it (ADR 0001, amendment of 2026-11-30) replaces the other reading for SD205. A document in force under that configuration gives SD205 when the head does not hold it in force under the configuration of the head, as the amendment of ADR 0001 of 2026-12-11 says. This includes a decision or a procedure that a `status-map` or the status of a root takes out of force. A way of case (d) that the diff writes stays a way, also when the diff edits the configuration. Another status that the diff writes gives case (d). A `status-map` that takes out a document with requirements gives the end of case (c). A document that SD202 reports gives no SD205, except a deletion of rule 4 where the base has SD202 as an error and the head has not. With another pin, or with a base configuration that does not parse, rule 8 does not apply.

Rule 9 (message): ``"`<id>` is in force in the base (`<type>`, `<status>`), and the head <end>; <way>"``. The 9 ends are ``gives it the type `<type>` ``, ``gives it no valid type``, ``holds it as a symbolic link, and `check` reads no change of its target``, ``deletes it, and the change of spec-dna.toml sets SD202 below an error``, ``puts it in the layer `<layer>`, which does not keep documents forever``, ``takes the requirements <keys> out of force``, ``ends it with the status `<status>`, which is not its way``, ``ends it with no status``, and ``does not hold it after the change of spec-dna.toml``. The way follows the type and the policy of the project. For case (c) with a delta, it says that the line must be in a spec that is approved before this change, in the base or by an approval commit, and it gives at most 3 lines ``REMOVE <id>#<key>@<hash>`` with the hash of the base, then `and <n> more`, and names `spec-dna mv <id>#<key>`. For a type, it says to restore the type, or to write a new document and end this one in its way. The target is the base id. The line is 1, of the head document, or of the base path under rule 8.

Rule 10 (new): each SD205 is new, as each finding of `transitions` is. `check --json` gets no new field.

Rule 11 (proof of `upgrade`): the proof of a plan of `upgrade` counts an error of SD205 as it counts an error of SD202. `upgrade` reads the base with its plan, so a type that its plan changes gives no SD205.

Rule 12 (note of `upgrade`): `upgrade` to 0.9.3 prints a note for each document of a `forever` layer with `was-type` whose type is not `research`. The note names the path, says that from 0.9.3 its deletion gives SD202, and gives the clear: keep the document and set an end status, or move it with `spec-dna mv`. A project with no such document gets no note.

Rule 13 (cost): a diff in which no document in force ends starts no new git program. Where one ends with a `REMOVE` line and `approval = "branch"`, rule 5 reads the approval commits.

Rule 14 (`import`): `import` of an unfinished feature of a tool can change a document in force into a document of a change under the same id. SD205 reports it, because `check` cannot tell this from a hand edit. The owner chose this on 2026-12-11. `import` prints 1 note for each such document: it names the path that the document has before the import, says that `check` reports SD205 for it in this change, and gives the way to pass: set `SD205 = "warning"` in `[rules]` in a change of its own, merge the import, then remove the rule.

## Interfaces

- None: no interface document describes these commands, and reference pages describe them. The contracts that change are the code SD205, its row in the profile table, the exemption of SD202, a note and the proof of `upgrade`.

## Decisions

- [[adr/0001-information-model]]
- [[adr/0009-upgrade-from-0-5]]
- [[adr/0003-distribution]]

## Concerns

- [x] A current project gets a new error in `standard` and `strict` for a type change, a retirement or a removed requirement with no way. Resolved: the owner ordered the error, and the upgrade notes give a clear under each policy.
- [x] A pull request of `finish` that applies `REMOVE` lines and retires the document in the same diff must pass. Resolved: row 24 of the design has a test.
- [x] `upgrade` and `import` must give no new error, and `layer add summaries` and `init --reconfigure` must give none where no document in force changes its type. Resolved: a test covers each.

## Open questions

- [x] does SD205 report a requirement that leaves a document that stays in force? Answer: yes, case (c), from the words of the owner: the way of a requirement is a `REMOVE` line of an approved delta.
- [x] does SD205 report each change of type? Answer: yes, from the words of the owner.
- [x] a successor decision in the same pull request, and a pull request that changes only `spec-dna.toml` and turns a code off, stay named limits. Answer: yes.
- [x] `was-type` lifts SD202 for a `research` document only, and SD205 is a warning in `lite`. Answer: yes.
