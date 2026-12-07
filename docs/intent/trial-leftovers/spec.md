---
status: approved
---
# The leftovers of trial A on 0.9.0: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. Rules 1 to 7 are the amendment of 2026-12-07 of [ADR 0032](../../adr/0032-acceptance-in-one-pass.md#2026-12-07-the-record-of-a-change-of-documents-only).

Rule 1: A document path is a path that the code tree leaves out only because a glob of `[evidence] tree-exclude` matches it. A path under `.spec-dna/`, a path in a folder of the `intent` layer, a tool file and a report are no document paths. `tree::is_code_path`, `tree::entries_of` and the code tree of the test reports ([ADR 0024](../../adr/0024-test-report-as-evidence.md)) do not change.

Rule 2: `accept` and `accept --brief` compose `paths` in 4 steps, and they stop at the first step that gives a path. Steps 1 and 2 are the steps of 0.9.0: the code paths of the diff against the base that `scope` matches, then the code paths since the first parent of the commit that added the plan. Step 3 gives the document paths of the diff that `scope` matches. Step 4 gives the document paths since that commit. Steps 3 and 4 leave out each kind of document that `finish` writes (the writes of `src/finish.rs`): the document of each line of the delta of the spec, each roll-up document, and each generated index (a document with `generated`). `paths` is sorted, with no duplicate. A record of step 1 or 2 has the bytes of 0.9.0.

Rule 3: `tree` is the hash of `paths` in the form of `record::tree_hash`. The entry of each path comes from the reader of the code tree: the git index, the object id of the file on disk where it differs from the index, and the index alone with `--staged`. A document path gets its entry from the same reader, with no filter of the code tree. A path that the tree does not have gives `absent`. A record of code paths has the hash of 0.9.0. One function gives the entries to the 4 places that hash `paths`: `accept`, `stale_reasons`, and the 2 hashes of the follow-up chain. The record format stays 2.

Rule 4: When `paths` holds document paths, `accept` refuses (exit code 1) an uncommitted edit of a document path that `scope` matches, as it refuses uncommitted code in `scope`.

Rule 5: SD928: `paths` holds code paths only, or document paths only. A record with both gives SD928 with the message ``"`paths` mixes code paths and document paths: `<code path>` and `<document path>`"``. A path that is neither keeps the message of 0.9.0. Each path matches `scope`, as in 0.9.0. The rule "`paths` is empty, and a task of the plan has `Files:` with a path" stays. A record of 0.9.0 with `paths = []` and `Files: none` in each task stays valid.

Rule 6: SD929: the compare of the hash reads the entries of rule 3. Thus an edit of a listed document after the acceptance makes the record stale, also an edit that a base commit brings into the test merge. The clause "the diff has a code path that `scope` matches and `paths` does not list" stays for code paths only: a code path that the diff gets after the acceptance makes a record of documents stale. A document that `paths` does not list makes no record stale.

Rule 7: The fixed text of the brief and `BRIEF_FORMAT` do not change. The block `=== paths ===` lists the documents in place of `none`. The block `=== roles ===` lists the roles of `[owners]` that match `paths`, as in 0.9.0, so a glob of `[owners]` for documents can name a role there. The need of a role (SD933) reads the code paths of the diff, as in 0.9.0.

Rule 8: When SD935 reports an archive file that the diff adds, because no folder record is in the base or in the commits of the branch (the message that ends with "so no `finish` moved it"), `check` prints one note on stderr after the summary line, as the note of an older `--base`: ``note: <n> archive file(s) that the diff adds have no folder record in the base or in the commits of the branch, as after a squash merge or a merge commit; if their changes merged before, the base <12 characters> is older than the default branch: pass --base <the tip of the default branch>, or run git remote set-head origin <branch>``. `<n>` counts these archive files, and `<12 characters>` is the start of the lifecycle base. The diagnostics, the exit code and `check --json` do not change. Where SD935 is off, the note does not show.

Rule 9: `evidence run` with no `[evidence] reports` exits with code 3 and the message ``"`evidence run` needs `[evidence] reports` in spec-dna.toml: set it to the globs of the report files. Until the key is set, a wrapper such as a CI step or a `make` target runs the test command alone, with the guard `grep -q '^reports *= *\[ *"' spec-dna.toml` (docs/guides/change.md#turn-the-reports-on-in-2-pull-requests)"``. `evidence stamp` has the same text with its own name.

Rule 10: The 3 lines "`upgrade` adds no key" of the CHANGELOG of 0.9.0 say: `upgrade` adds no key of 0.9.0. As in 0.8.2, a project with agent files of its own and a `[harness]` table of a level other than `none` gets the line `return-states = []` when the file has no such key, and the line `card-agents = ["spec-dna"]` when the file sets `subagent-card = true` and has no such key.

Rule 11: The section "Turn the reports on in 2 pull requests" of the change guide gives 2 more cases, with the facts of task t10.

The first case is a project whose reports are on the machine of a person. CI runs `spec-dna check` with no `--reports`, because it has no report. The guard goes into the wrapper of the tests. `finish` reads the reports when the key is set, so the person who runs `finish` first runs the wrapper and `spec-dna check --reports`. Before the merge of pull request 2, the owner runs the wrapper with the key and `spec-dna check --reports --base origin/HEAD` on the machine.

The second case is a change in flight. A branch that does not have the key keeps the rules of the tags alone. After the merge of pull request 2, merge the base into the branch, run the tests with `evidence run`, then `check --reports` and `finish`. A record that an acceptor wrote before stays fresh, because the key changes no tracked path of the code tree (a tracked report gives SD615).

## Interfaces

- None: no interface document describes these commands, and reference pages describe them. The contracts that change are the rules of a valid record (SD928) and of a stale record (SD929) for a change of documents only, the block `=== paths ===` and the line `tree` of the brief of such a change (rules 1 to 7), a note of `check` (rule 8), and the message of an exit code 3 (rule 9). No code, key, command, option, exit code or JSON field is new.

## Decisions

- [[adr/0006-change-lifecycle]]
- [[adr/0024-test-report-as-evidence]]
- [[adr/0025-independent-acceptance]]
- [[adr/0032-acceptance-in-one-pass]]

## Concerns

- [x] `finish` writes 4 kinds of file: the archive file, the document of each delta line (an existing document or a new one), the roll-up documents, and the generated indexes whose entries change. A record that lists such a document would be stale after `finish`. Resolved by rule 2: steps 3 and 4 leave out each document of the 3 kinds, and the archive file is no document path. Task t4 proves it with a glob in `Files`, a delta that writes a document that the glob matches, and a generated index under the glob.
- [x] A document that many changes edit, such as a CHANGELOG, makes an open record of documents stale when a base commit edits it. Resolved: ADR 0025 reads such an edit as a conflict of meaning for code too. The cost is one more acceptance run, and the CHANGELOG names it.
- [x] A document that the diff adds or edits after the acceptance, and that `paths` does not list, makes no record stale. Resolved: a stated limit (rule 6). The clause for documents would need the documents that `finish` writes in each check of SD929.
- [x] Item 4, option (a): `check` skips an archive file that came through commits that merged on the default branch. Rejected: without the network, no fact of the history tells a squash commit of a merged pull request from a commit of the branch. A branch can write an archive file by hand and delete the folder in one commit, and it can make a merge commit. Thus (a) lets a branch lower SD927, SD929 and SD935 with its own commits, which ADR 0032 forbids. Resolved by rule 8: a note, and no diagnostic changes.
- [x] `git remote set-head origin --auto` reads the default branch of the source. In a clone of a local checkout whose `master` is 82 commits behind, it kept the old base and the 64 errors. `--base HEAD` and `git remote set-head origin <branch>` gave 0 errors (measured on 2026-12-07). Resolved: the note names `--base` and `set-head origin <branch>`, and not `--auto`.
- [x] A merge by rebase or a fast-forward merge keeps the folder record on the first-parent line, so an old base gives the false SD929 with no note. Resolved: a stated limit in `docs/diagnostics.md`.
- [x] The note is for a person, and the diagnostics carry the facts. Resolved: `check --json` gets no field, as for the note of an older `--base`.

## Open questions

- [x] Q1 (item 4): rule 8 gives a note, and the 64 errors still show until the base is right. The order of the owner was "fix it". Is the note enough? Recommended: yes. The other option skips the archive checks when the base comes from `origin/HEAD`. It lowers the gate of the local hook for each branch, and it needs a second amendment of ADR 0032. Answer: accept the note. The cause is the set-up of the trial, not a plain clone.
- [x] Q2 (item 5): no tag `v0.9.0` exists. Do the corrections of rule 10 and the entries of this change go into the section 0.9.0, or into a new section? Recommended: the section 0.9.0, before the tag. Answer: the section of 0.9.0.
- [x] Q3: does the owner accept the amendment of 2026-12-07 of ADR 0032 before task t3? Answer: yes, the owner accepted it on 2026-12-07.
