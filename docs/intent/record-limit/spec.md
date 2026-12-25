---
status: approved
---
# A record for a large change: spec

## Delta

None. This repository has no layer of requirements. The change sets these rules. [ADR 0054](../../adr/0054-a-record-for-a-large-change.md) gives the reasons. Rules 13 and 14 fix 2 defects that a project found with a build of this change on 2026-12-18.

Rule 1 (stored scope): `accept` writes in `scope` each pattern of the scope of the change, except each pattern that is equal to an entry of `paths`. The order stays sorted. `accept --brief` shows the same list in the part `scope`. `BRIEF_FORMAT` does not change. The fixed text of the brief changes only as rule 14 says.

Rule 2 (a record of 0.9.3): the reader does not change `scope`. A record whose `scope` holds entries of `paths` stays valid. SD928 makes its brief again from its own `scope`, so the compare of its brief gives the result of 0.10.0.

Rule 3 (SD928): the rule "`paths` lists `<p>`, which `scope` does not match" goes. The rule "`scope` is empty, and the plan has a path in `Files`" applies only when `paths` is empty too.

Rule 4 (SD929, the compare of the scope): the compare removes each entry of `paths` from the patterns of the plan and from `scope` of the record. A pattern of the plan that is not in `scope` gives the message of 0.10.0 ("the scope of the plan has the pattern ..."). A pattern of `scope` that the plan has not gives the message of 0.10.0 ("`scope` of the record has the pattern ..., and neither the plan nor `[change] shared-paths` has it"). An entry of `paths` that no pattern of the plan and no glob of `[change] shared-paths` covers goes into the same message. The message lists the patterns in one sorted list.

Rule 5 (SD929, the match of a changed path): the check of a changed path that `Files` covers only through a bare name, and the check of a glob that `[change] shared-paths` added after the base, read `scope`, `paths` and `[change] shared-paths` together.

Rule 6 (a second acceptor): `accept` adds an acceptor entry only when `scope` of the record is the list of rule 1 now. Else it refuses with the message of 0.10.0: "the code that `<record>` lists changed since the record: its `scope`, `paths` or `tree` differ from the repository now; delete the record and accept again".

Rule 7 (the key): `[change] max-record-bytes` is an integer from 16,384 to 65,536. The default is 16,384. Another value or type is exit code 3 with the message "`change.max-record-bytes` must be an integer from 16384 to 65536". The head configuration gives the value.

Rule 8 (`accept`): `accept` refuses a record text over the value of the key: a skeleton, a record with a new acceptor entry, or a record with a new follow-up entry. When the value is less than 65,536, the message ends with "; `[change] max-record-bytes` can raise the limit to 65536 bytes, in a change of its own". The cause "other" names `scope` and the proof entries first.

Rule 9 (SD928): a record in the folder of a change with more bytes than the value gives SD928: "the record has `<n>` bytes, and `[change] max-record-bytes` allows at most `<value>`".

Rule 10 (the ceiling): the reader of each record refuses a text over 65,536 bytes, as before: "the record has `<n>` bytes, and a record has at most 65536". An archive file needs only the ceiling.

Rule 11 (the chain): the budget of 16,384 bytes for the diff of a chain of follow-ups does not change.

Rule 12 (a large change): a change of 166 code paths under 2 globs, whose plan lists each code path as an exact path in `Files`, gets a skeleton under 16,384 bytes. 0.10.0 refuses the same change. A record of that change with 8,000 bytes of findings passes SD928 and `finish` with `max-record-bytes = 32768`, and gives SD928 with no key. A record of that change with 24,000 bytes of findings gives SD928 with `max-record-bytes = 32768`.

Rule 13 (SD910, the plan of the base): with `[change] approval = "branch"`, a commit of the branch changes a path under `Files`. Before the commit, an approval commit of the branch approved the plan, and the head keeps that approval. When the `Files` of the plan at that approval commit do not have the path, SD910 reads the plan of the base tree. If the base tree approves the plan, and its `Files` in the base tree have the path, SD910 reports nothing for that commit. Else SD910 gives reason 8, as before. The other reasons do not change: a step back of the plan at the head gives reason 9, and work on a `draft` plan of the branch gives reason 2, also when the plan of the base tree has the path.

Rule 14 (the brief): the brief of format 2 names the value of `[change] max-record-bytes` in its rule of the size: "at most `<n>` bytes", with a comma between each group of 3 digits. With the default, the fixed text of the brief is the text of 0.10.0. The part `scope` of the brief has no entry of `paths` (rule 1), so the hash of a new brief of a change with an exact path in `Files` differs from the hash that 0.10.0 gives for the same change. The brief of an entry that exists stays valid, because SD928 makes it again from the `scope` of its record. SD928 makes the brief of an entry again with the configuration of the commit that added the entry. Thus a later commit that changes the key does not change the brief of an earlier entry. A rebase of the branch over a commit that raises the key changes the configuration at the commit of the entry, so SD928 then reports the brief of the entry: accept again. The brief of format 1 keeps its text. No rule limits the size of a brief.

## Interfaces

- None: no interface document describes these commands, and reference pages describe them. The contracts that change are the format of the record (`scope`), the rules of SD928 and SD929, the refusals of `accept`, the key `[change] max-record-bytes`, the sentence of the size in the brief and reason 8 of SD910.

## Decisions

- [[adr/0025-independent-acceptance]]
- [[adr/0044-a-base-follow-up]]
- [[adr/0003-distribution]]
- [[adr/0012-approval-in-the-branch]]

## Concerns

- [x] A record of 0.9.3 or 0.10.0 whose `scope` holds an entry of `paths` cannot get a second acceptor from 0.10.1. Resolved: the refusal of rule 6 ends with "delete the record and accept again" (`a_record_of_0_9_3_gets_no_second_acceptor` in `tests/accept_large.rs`), and the release page of 0.10.1 names the same fix.
- [x] The compare of SD929 is less strict in 2 cases (ADR 0054, "Consequences"). Resolved: in both cases `paths` and `tree` do not change, and a pattern of the plan still covers each entry of `paths`, so the record covers the same code. When no pattern of the plan covers an entry of `paths`, the record is stale (`a_plan_that_drops_a_listed_path_makes_the_record_stale`). ADR 0054 lists the 2 cases.
- [x] 0.10.1 adds a key in a patch release. Resolved: the default is 16,384, the limit of 0.9.3 and 0.10.0 (the unit test `the_key_max_record_bytes_has_a_default_and_bounds` of `src/config.rs`), and the release page of 0.10.1 names the key. The patch release 0.8.2 also added 2 keys (`[harness] return-states` and `card-agents`).
- [x] Rule 13 lets the plan of the base tree clear a path that an approval commit of the branch does not have. Resolved: a branch cannot change the base tree. The plan of the base tree came through a pull request of its own, with the review and the approval commits of that pull request (ADR 0054, "The plan of the base tree"). The rule reads the `Files` of the base tree, not of the head, so an edit of the plan in the branch adds no path. The tests `a_plan_that_the_base_approves_covers_a_path_that_an_older_approval_of_the_branch_lacks` and the 5 controls of `tests/branch_approval.rs` give the result of each case.

## Open questions

- [x] Is 65,536 the right maximum? Answer (the owner, 2026-12-18): yes, 65,536. It is the limit of an eval file and of an audit file, and 4 times the old limit.
- [x] The head gives the value of the key (option (i) of ADR 0054). The head also sets the severity of SD503, so when the head has SD503 off (also by the same edit of `spec-dna.toml`), a branch with code raises its own limit, and `check` reports nothing. Keep option (i), or read the stricter value of the head and the base (option (ii)), as for `higher-risk-acceptors`? Answer (the owner, 2026-12-18): keep option (i), as built. The raise stops at 65,536 bytes, the diff of `spec-dna.toml` shows it, and a higher limit lets no record pass that breaks another rule.
