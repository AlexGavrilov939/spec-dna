---
status: approved
---
# Three fixes of the bind of a `covers:` tag: a name on the next line, a wildcard for the cases of a test, an empty report: spec

## Delta

None. This change adds, changes or removes no requirement, because this repository has no layer of requirements. It changes 3 rules of the bind:

Rule 1: Test head over 2 lines. When the first code line under a tag is a call head that ends with `(` after the name of the call (`it(`, `test(`, `specify(`, `it.each([...])(`), the scanner joins the next code line, and it reads the title from that line. A head that the scanner reads on one line today reads the same on 2 lines. The scanner covers each call form of the table in [the test report page](../../test-report.md#how-a-tag-binds-to-a-test-case). It also covers the title of a group head.
Rule 2: Wildcard. A `case:` value that ends with `*`, with 1 or more characters before it, binds each case of the test file whose name starts with the text before the `*`. A case with the `file` of another file is no case of the tag. A case with no `file` is in the set, own when a full field ties it to the test file, else weak (SD621), and a weak case that failed fails the tag, as for an exact name. So a test of another file whose name starts with the same text can fail the tag. A tag that stands above no test has no test under it. The `*` is no other part of the value. A value with no `*` binds the cases whose name equals the value, as before. A wildcard that binds no case gives the reason `no-case`. A wildcard that binds a case of another test is a weak bind (SD621 `not-unique`). A case is of another test of the tag file when its name is the name of that test, or when it is a row of that test: the name of the test before a row tail or a `/`, or a title that a template of that test makes. The test under the tag is no other test.
Rule 3: Empty report. A report file of 0 bytes, or with only white space, gives the message `empty` and the path of the file at `evidence stamp`, `evidence run` and SD615. `stamp` of the other reports still stops.

## Interfaces

- None: no interface document describes `check`. `docs/test-report.md`, `docs/diagnostics.md` and `docs/commands.md` give the rules.

## Decisions

- [[adr/0024-test-report-as-evidence]]
- [[adr/0034-the-identity-of-a-test-case]]

## Concerns

- [x] The reference binder in `src/evidence.rs` and the binder must agree on the 3 rules. Resolved by the plan: the parity test passes with a row for each rule.
- [x] The runner fixtures hold real reports. Resolved by the plan: the layout is in a fixture source file and `tests/fixtures/runners/generate.sh` writes the reports again. No report is edited by hand.
- [x] The wildcard changes line 136 of ADR 0024 ("binds the cases whose name equals the value"). The owner said yes in the chat of this session, for the opt-in wildcard only. The amendment is dated and names no other change. It stands in ADR 0034, because ADR 0024 has 9 characters left under the hard budget (SD702). ADR 0024 does not change.

## Open questions

- [x] Which rule binds all cases of a parameterised test? Answer of the owner: an opt-in `*` at the end of the value. A head rule is out.
