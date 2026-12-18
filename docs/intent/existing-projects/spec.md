---
status: approved
---
# An existing project that migrates gets ordered: spec

## Delta

None. This repository has no layer of requirements. The change sets the rules below. Each rule names the text that holds its detail. If a rule here and that text differ, that text is correct.

### `stats --order` (ADR 0045, design item 7)

Rule 1: `spec-dna stats --order [--list] [--json]` prints the budget debt by type (documents and characters over the hard budget), the documents that `context` serves to each target (count, characters, and the characters and form that each request gives them by rule 14), the share of active requirements that a summary pins, and the requirement lines that `check` does not read.

Rule 2: it reads files and git only. It has no threshold. Exit codes: 0 printed, 2 usage, 3 configuration, 4 git. `--order` with `--sdlc` is a usage error, and `stats` with neither stays one.

Rule 3: one function says which documents `context` serves to each target. Rules 1, 9 and 11 use it. One function gives the form and the characters of the first tier for a share. Rules 1, 8, 11 and 14 use it.

### The type change (ADR 0048, ADR 0047)

Rule 4: SD205 accepts a type change of a document in force only in the directions `procedure` to `rule`, `requirements` or `interface`, and `requirements` to `rule` or `interface`, with the conditions of ADR 0048, "The type change". Each other type change of a document in force gives SD205 as in 0.9.3.

Rule 5: the budget check counts the size of the base after a type change only when SD205 accepts the change. Each other change of type compares like a new document (SD702). This closes issue #283.

Rule 6: the renames of the diff are those of ADR 0047, "The comparison". They come from the 2 trees, not from the similarity match of git.

Rule 7: `spec-dna mv <doc> --type <type>` changes the type, adds the required headings and moves the file when its place gives the old type. It checks first and writes nothing when the check fails (ADR 0048).

### `adopt` (ADR 0045)

Rule 8: `spec-dna adopt [--dry-run] [--answers <file>]` runs the steps of binding rules and top files, and of budget debt. It needs a clean tree and an answer for each change, proves the result before it writes, moves files with `git mv`, never commits and never deletes a document. A change of `spec-dna.toml` is a run of its own. A second run after the commit changes nothing. At the end it prints `stats --order` before and after. A run that changes documents adds a note when, after it, the rules and top files for each target are short entries (rule 14). The exit codes, the candidate signals and the offered types are those of ADR 0045.

Rule 9: `SD907` (group `layers`, off in `lite`, a warning in `standard` and `strict`) reports a project of 30 documents or more in which `context` serves no document to each target.

Rule 10: `init` edits no document. With 30 documents or more it prints the candidates and names `spec-dna adopt`.

### Search with no target (ADR 0046)

Rule 11: `spec-dna context --query "<words>"` with no target and no `--path` prints at most 5 lists: the rules and top files that apply to each target, at most 3 summaries, 10 documents or up to 15 when the scores are close, at most 3 inactive documents and at most 3 documents of `research` and of `on-request` layers (ADR 0046, amendment of 2026-12-15). Its lists serve no section text. When the full text of the first list is over the share of rule 14 at the budget of the search, each item of the first list has the read line of rule 14. Then a part after the first list holds the best section of each document of the first list that the list of documents would hold (ADR 0053). The search stays inside the budget, except the lines of the first list and their read lines, which are never cut. It is deterministic. `--json` has the shape of ADR 0046, and the key `matched` when the part has a section. A query with a target keeps its form of 0.9.3, with the changes of rule 14.

Rule 12: the rank adds a weight for the title, and the prefix rule for a word with a letter outside ASCII (ADR 0046, "The rank"). The retrieval benchmark of `bench/` sets the weight.

Rule 13: in `standard` and `strict`, `init` and `upgrade` write the line of ADR 0053, and the skill description and step 1 of the skill body of ADR 0046. The line tells the agent to run `spec-dna show <id>` before it answers on the subject of a rule marked `not the text`. It does not name the 5 disciplines. With its marker, it has 400 bytes or fewer. Step 1 ends with the 2 sentences on a short entry of ADR 0053. In `lite` they keep the 3 texts of 0.9.3. The adapter check reads the text of the profile.

Rule 14: in `context` with a target or a `--path`, the rules and top files of the first tier are in full only when they fit in the share of ADR 0045 (amendment of 2026-12-16), a constant part of the budget that the tier `change` leaves. Above it, each one is a short entry, or in full while the share has room. A short entry has its id and title, a read line that says that it is not the text and gives `spec-dna show <id>`, at most 12 headings and its title section. With `--query`, a document of the tier with a section that has a score above 0 packs first. It is in full if it fits in the share. Else its sections that match are in its short entry, by score, while the share has room (ADR 0053). No document of the first tier drops out of the output.

### Budget debt (ADR 0047)

Rule 15: step 4 of `adopt` writes `[budgets] growth = 0` and `amendment-growth = 4000`. A project that does not run `adopt` keeps its values.

Rule 16: with the optional key `budgets.amendment-growth`, no budget comparison counts the growth of the amendment sections of an accepted decision up to that value. An accepted decision that crosses the hard budget by that growth alone gets SD704 that is not new.

Rule 17: an edit of the body of a document in debt makes SD704 new only when the entry `SD704 = "error"` of `[rules]` gives the severity. The profile `strict` alone and the entry of the group `budgets` do not.

Rule 18: `spec-dna mv <doc> --split` proposes the parts from the level 2 sections, shows them and moves them with the section move of today. Old ids stay as aliases and links still resolve.

### The chain of replacements (ADR 0048)

Rule 19: SD402 accepts a `superseded` decision whose successors lead to an `accepted` decision, and SD205 reads the same chain. SD403 still reports a cycle.

### The links of a locked text (ADR 0048, issue #282)

Rule 20: SD405 also compares the link destinations of an accepted decision: a destination, an angle-bracket destination, a title, an anchor and the rest of a reference line. A link passes when it is the base link or the link that `mv` writes for a rename of the diff. The hash that a pin stores does not change: it keeps the form of 0.9.3, so a pin that 0.9.3 wrote stays true after `upgrade`. The `frozen` hash of one run reads more text as a link than 0.9.3 did, and it reads the link-like text of a code span or a code block as text.

Rule 21: no command writes a change that rule 20 refuses. `mv`, `index`, `upgrade`, `import` and `adopt` prove their result with rule 20, and list each link of a locked text that they do not rewrite.

### Upgrade

Rule 22: `upgrade` of a project of 0.9.3 moves the pin and the adapter text of its profile, and a second run changes nothing. On a tree pinned to 0.9.3, a binary of 0.10.0 runs the binary 0.9.3 of the versions folder, as ADR 0036 says.

### Refusals and notes after the measurement (ADR 0049, amendment 2026-12-17; ADR 0053, amendment 2026-12-17)

Rule 23: `adopt` and each command that reads a document as text and writes it back stop with an error before they write, and name each file that is not UTF-8. No command writes U+FFFD in place of a byte. `init` does the same for a `CLAUDE.md` or `AGENTS.md` that is not UTF-8.

Rule 24: `mv`, `mv --type`, `adopt`, `import` and `upgrade` find a link to a moved document in each written form of its destination: angle brackets, percent-encoding, an anchor, a title, a reference definition and an image. They rewrite it in a plain document with the style kept, and list it in a locked text, as rule 21 says.

Rule 25: `init` refuses a `CLAUDE.md` that is a link, and each other file that it writes through a link, before it asks its first question. It writes nothing.

Rule 26: a search with a query that has no term prints a note that nothing was ranked, and `--json` has the key `note`. The read line of a short entry quotes an id that needs it for a POSIX shell. `adopt` prints a note for a new `rule` that has lines that `check` does not read.

## Interfaces

- None: no interface document describes these commands, and reference pages describe them.

## Decisions

- [[adr/0045-the-adopt-flow-and-the-binding-rules]]
- [[adr/0046-search-with-no-target]]
- [[adr/0047-budget-debt-and-the-split-of-a-document]]
- [[adr/0048-changes-of-a-document-in-force]]
- [[adr/0049-the-release-condition-of-0-10-0]]
- [[adr/0053-rules-that-match-a-query]]

## Concerns

- [x] A current project gets new errors from SD405, SD702 and an explicit SD704 entry. Resolved: ADR 0003 allows a fix of an error rule, and the release notes list each one.
- [x] `context <target>` changes for a project with long rules (rule 14). Resolved: the owner accepted it with the design.
- [x] The output of `check` must not get slower. Resolved: the paired benchmark against 0.9.3 stays within 1.10.

## Open questions

- [x] In what order do the slices land, when `adopt` needs `mv --type`? Answer: in the order of the owner. The slice of `adopt` also brings the renames of the diff, the type change and rule 5.
