---
status: approved
---
# The first summary, the cost of a session, `outline` for shell and YAML, and the notes of `upgrade`: plan

## Files

- `docs/guides/first-summary.md` The steps of the first summary.
- `docs/README.md` The link to the guide.
- `src/rollup.rs` The hint in SD644.
- `src/templates.rs` The hint in the message of `new summary`.
- `src/transcript.rs` The assignment of a session, `--change`, `unassigned` and the advisor calls by class.
- `src/main.rs` The option `--change` of `transcript`, and `upgrade --json` with `notes`.
- `src/outline.rs` The rules for shell and YAML.
- `src/upgrade.rs` The list of the files that name the old version or tag, the acceptance records that stay valid, and the field `notes`.
- `tests/cli.rs` The tests of the assignment of a session and of the advisor rows.
- `tests/fixtures/transcripts-cost/` The transcripts of 2 changes and of a session with no change.
- `tests/outline.rs` The tests of the outline for shell and YAML.
- `tests/fixtures/outline/` The fixtures of a shell script and of a YAML file.
- `tests/golden/outline/` The golden files of the outline of the shell and the YAML fixtures.
- `tests/init_profiles.rs` The tests of the notes of `upgrade` and of `--json`.
- `tests/rollup_checks.rs` The test of a project that gets its first summary.
- `docs/commands.md` The sections `outline`, `upgrade` and `transcript`.
- `docs/test-report.md` The list of the languages of `outline` in its limit 5.
- `docs/transcript.md` The rule of the assignment, and the advisor rule as text that no check reads.
- `docs/harness.md` The sentence that the advisor rule is text that no check reads.

## Order

The responsible agent of t1 and t2 is `hygiene-engineer`, of t3 and t4 `transcript-engineer`, of t5 `context-engineer`, of t6 and t7 `init-engineer`, and of t8 `docs-editor`.

- [ ] t1: Write the guide of the first summary and link it. Files: `docs/guides/first-summary.md`, `docs/README.md`. Verify: `pre-commit run --all-files`. Hours: 2.
- [ ] t2: Add the hint to the message of `new summary` and of SD644, and the test of a project that gets its first summary. Files: `src/rollup.rs`, `src/templates.rs`, `tests/rollup_checks.rs`. Verify: the test passes. Hours: 3.
- [ ] t3: Write the tests of #154 that fail before the fix: 2 changes and a session that edits the files of the second; a session on no change; the option `--change`; the advisor rows. Files: `tests/cli.rs`, `tests/fixtures/transcripts-cost/`. Verify: the new tests fail on the base. Hours: 3.
- [ ] t4: Assign a session by the option, then by the branch, then by the paths that it touched; report the rest as `unassigned`. Report the advisor calls by the class of the change. Files: `src/transcript.rs`, `src/main.rs`. Verify: `cargo test --test cli transcript` passes. Hours: 6.
- [ ] t5: Add the outline rules for shell (functions) and YAML (top-level keys) with fixtures and tests. Files: `src/outline.rs`, `tests/outline.rs`, `tests/fixtures/outline/`. Verify: `cargo test --test outline` passes. Hours: 4.
- [ ] t6: List the files outside the set of `upgrade` that name the old version or tag, and say which acceptance records stay valid after its commit. Files: `src/upgrade.rs`, `tests/init_profiles.rs`. Verify: the tests on the fixtures of 0.8.1 pass and a second run is silent. Hours: 4.
- [ ] t7: Add `notes` to `upgrade --json`. Files: `src/upgrade.rs`, `src/main.rs`, `tests/init_profiles.rs`. Verify: the test of the `--json` output passes. Hours: 2.
- [ ] t8: Write the reference pages. The entry of the CHANGELOG is left to the release change. Files: `docs/commands.md`, `docs/transcript.md`, `docs/harness.md`. Verify: `pre-commit run --all-files`. Hours: 3.
- [ ] t9: Run the independent check and the acceptance pass, and finish the change. Files: none: finish deletes the folder of the change. Verify: `spec-dna finish guide-and-leftovers --dry-run`. Hours: 2.

## Risks

- The change `harness-states` edits `src/upgrade.rs` and `docs/commands.md` too. This change starts after `harness-states` merges.
- A transcript has no branch for some agents. Then the paths decide, and a session with no match is `unassigned`.
- A project can have a file that names the old version in prose, and the list shows it as a candidate only.

## Proof

Each test fails before the fix, unless it says "guard".

- 2 changes, and a session that edits the files of the second: the cost goes to the second. Before: it goes to the only started change.
- A session that no rule assigns is `unassigned`, and `--change <slug>` assigns it.
- Advisor calls are reported by the class of the change, with a row for `unassigned`.
- `outline` of a shell script lists its functions, and `outline` of a YAML file lists its top-level keys. Each output is short for a long file.
- `upgrade` prints the files that still name the old version or tag, edits none of them, and names the acceptance records that stay valid. `upgrade --json` has `notes`. A second run is silent (guard).
- Guards: a project with one started change and a session on its paths keeps its cost.

`pre-commit run --all-files`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass, `checker` reports no open blocker, and the record of the acceptor has the result accepted.
