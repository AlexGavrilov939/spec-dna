---
status: accepted
---

# 0034. The identity of a test case

## Context and Problem Statement

[ADR 0024](0024-test-report-as-evidence.md) binds a `covers:` tag to the cases of a test report. Its amendment of 2026-11-25 makes the rule one invariant: a bind is silent only when each case has the identity that the scanner builds from the test under the tag, and a case leaves the set only by a field that the report and that identity both hold in full. The check of part A of 0.8.1 left 3 holes open, and reports of real runners showed 2 more:

- B2: a `classname` of one word read as another file, so the failed case of the test left the set, and a passed case of another test proved the tag. gotestsum `relative` writes `.` for the root of each module, so a tag of one module bound the case of another module with no SD621.
- B3: a failed case of another language, whose `classname` names no file of the code tree, failed a tag whose own case passed.
- B4: 2,000 tags on one title took 171 s.
- jest-junit writes a space before the title of a test outside a group, and Vitest can write a title as the `classname`. The own case then left the set by its name.

ADR 0024 has 9 characters of room under the hard budget of a decision. On 2026-11-27 the owner decided that this new ADR holds the rules, and that ADR 0024 and the budgets stay as they are. How does a case of the test under a tag never leave its set, while a case of another test never fails it?

## Decision Outcome

The identity of a case is its locator and its head. The head is the name without the row tail. The locator is the first of these that the case has: the `file`, a `classname` that is a path, a binary id with `::`, a folder path, a dotted name of 2 or more segments, and a word. A `classname` with a space, or equal to the name, is a title and no locator. The identity takes the `file` and the `classname` of the test case itself, and the `classname` is the suite of the case. spec-dna does not read the `name` of the `testsuite` element (answer of the owner of 2026-11-27). The rule:

- A full locator (each kind but the word) that names no reading of the tag file makes the case another test, also in a pair that no row lists. It does not need to name another file of the code tree. Where the row of the tag ties the case by the built identity (nextest, Go, and a class chain of the JVM or .NET), the fields of the row decide, as in part A.
- A word is relative to a root that the report does not give. It never makes a case another test by the step "another file". In the row of the tag, it ties the case only when its readings name one file or folder of the code tree, and it makes the case another test only when no reading names the tag file. `.` is the root of each Go module of the code tree.
- The built name of a call has the forms that the runners write with their defaults: a space before the title of a test outside a group, and the 3 joins of the titles. A `classname` that equals a title reading of the test is a title.
- A failed case never proves a requirement, in any profile. A case leaves the set only by one verdict of a closed list, and for each documented shape a runner writes the case of the test under the tag so that no verdict applies. The design gives the list and the proof.

The work of a tag does not grow with the cases of another file or another full name: 2,000 tags on one title add at most 1 s to a check. The detail is in [the design of part B](../design/0.8.1-b-binding.md).

## Consequences

- Good: a failed or skipped case of the test always counts, also through a word or a template of the runner.
- Good: a case of another language with a full locator never fails a passed test.
- Bad: a case of a runner that no row lists, whose full locator names no reading of the tag file, no longer proves a tag. The tag gets `no-case`, and `case:` binds it as a weak link.
- Bad: gotestsum `relative` and `short` give SD621 where part A was silent, when 2 Go modules share `.` or the name of a folder.
- Neutral: no new code, reason, key or JSON field.

## Amends

ADR 0024 is accepted, and its amendments name the design of part A. When the owner accepts this ADR, these rules apply in place of the named text:

- ADR 0024, the amendment of 2026-11-25, "the rule of the identity": the step of another file and the row of a case read the locator of this ADR. A word and a title never make a case another test by the step of another file.
- ADR 0024, "The proof and its states", the sentence "A requirement passed when at least one bound case passed and no bound case failed": a bound case is each case that no verdict of the closed list leaves out.

## Amendments

### 2026-11-28: a case leaves its set only by a test in another file

Status: accepted by the answer of the owner of 2026-11-28 to question Q4 of [section 8.8 of the design](../design/0.8.1-b-binding.md#88-questions-for-the-owner).

Probes of the build found false proofs through the first rule of "Decision Outcome": templates of jest-junit, a class of minitest in a module, and the forms `def` and `func` of other languages ([section 8.1](../design/0.8.1-b-binding.md#81-the-evidence)). These rules apply in place of that rule:

- A case leaves its set by its locator only when spec-dna finds its test in another file. The locator names a file of the code tree other than the tag file, and a definition of that file builds the head of the case. A word, `.` and a title name no such file. When the locator names the tag file, more than one file, no file of the code tree, or a file whose test spec-dna cannot read, the case stays in the set as a weak link (SD621).
- A field of the row of the tag that differs makes the case another test only for a tag file of the language of the runner of the row: `.py` for pytest, `.rs` for nextest, `.go` for Go, and `.java`, `.kt` and `.cs` for the JVM and .NET. For another tag file, the rule above decides.

Consequences:

- Good: "a failed case never proves a requirement" holds in each shape that the probes checked.
- Bad: in place of the second "Good" of "Consequences", a case of another language with the name of the test stays as a weak link in 3 shapes: its test file is outside the code tree, its locator is a word or a title, or spec-dna cannot read its test. Its fail then makes the tag unproven, with SD621 and no silent pass.
- Bad: in place of the first "Bad", a case of a runner that no row lists stays as a weak link, unless spec-dna finds its test in another file.
- Bad: a bind reads each test file that such a locator names, once in a run.

### 2026-11-28: a weak pass and a failed case of the same name

Status: accepted by the answer of the owner of 2026-11-28 to question Q6 of [section 8.10 of the design](../design/0.8.1-b-binding.md#810-the-shapes-that-still-break-the-invariant-2026-11-28), and by the answer of the same day that a skipped case of the name reads skipped.

- Where the set of a tag alone gives passed and has no passed own case, the tag reads failed when a case that names its test failed. It reads skipped when such a case was skipped and none failed. This counts each such case of the reports, also one that left the set. A tag with a passed own case, and a tag that binds no case, keep the earlier rule.
- A passed own case: a case of the set that has the built identity, where that identity is unique, and that passed (for one identity in more than one report: a pass and no fail).
- A case that names the test: its name has a name form of the test, and its head is a built head of the test in the row of the case. Where that row holds no full name, where the `file` or the locator of the case names the tag file, or, for a call, where the `classname` alone or followed by a space and the name is a full title of the test, the name form is enough. For `case:`, it is each case whose name equals the value.
- The tag keeps its SD621. SD616 and SD617 name the case that failed or was skipped, and `shared` is true. No new code, reason or field.
- Limits: one test that passed as its own case in one report, and failed in another report under a template or a runner whose field names another file or differs (S2 and S5 of the design). No option of Q6 closes them.

Consequences:

- Good: the shapes S1, S3 and S4 of the design no longer read passed.
- Bad: a tag with weak links only also reads failed when a test of the same name in another file or language failed or was skipped, for example an e2e test with the same titles.

### 2026-11-28: a test that runs again under another name, and a separator of jest-junit

Status: accepted by the answers of the owner of 2026-11-28 to questions Q7 and Q8 of [section 8.12 of the design](../design/0.8.1-b-binding.md#812-the-findings-of-the-checker-2026-11-28).

- A test of a class runs again in each subclass, and in Python a test also runs again in a module that imports it. spec-dna reads the test files of the code tree for 2 kinds of lines: a class whose bases name the class of the test, also through more subclasses (pytest, JUnit, Kotlin, xUnit and PHPUnit), and a Python `from` import of the test function or its class from the module of the test. Each gives a second full name of the test. A failed case of a second name makes the tag read failed, also when its own case passed. A passed or a skipped case of a second name changes nothing, so a second name never proves a tag. A class of the same name in another module counts too: it can give a false fail, never a false pass. An alias, a class that the code makes at run time, a plugin, a base outside the code tree and an interface stay limits.
- A case of a call in a chain of 2 or more groups also names its test when its name is the titles of the chain joined by one separator (with no letter and no digit), then one space and the title of the test. It counts as the amendment above says.
- The limit of the amendment above (S2 and S5) holds for both cases in 1 report or more.

Consequences:

- Good: with the default settings, a failed run of an inherited or imported test no longer leaves its tag passed.
- Bad: a bind reads the test files of the language of its tag once in a run.

### 2026-11-28: a correction of the second names

Status: accepted under the owner's word of 2026-11-25 for "ADR amendments that the fixes below need".

This corrects the amendment above. Its sentence "Each gives a second full name of the test" is not true for a class or a module that defines the test itself: such a subclass runs its own test, and question Q7 was about the same test that runs again under another name. [Section 8.14 of the design](../design/0.8.1-b-binding.md#814-the-second-check-of-the-second-names-2026-11-28) gives the detail.

- A subclass that defines the test itself, and each class below it, gives no second name: in Python a definition or a binding of the name in its body, in Java, Kotlin and C# a method of the name with the parameter types of the test, and in PHP a function of the name. A method with other parameter types keeps the second name.
- An import gives a second name only at the module level, and only when no later line of that module binds the name again.
- When the read of the test files reaches its bound, or a class header has no end within its bound, each failed case of the name of the test under another class counts as a case of a second name. That can give a false fail, never a false pass.

### 2026-11-30: a wildcard for the cases of a test (0.8.2)

Status: accepted by the word of the owner of 2026-11-30 for the opt-in wildcard only (the change `bind-fixes`).

This amends the sentence "`case:<name>` binds the cases whose name equals the value" of [ADR 0024](0024-test-report-as-evidence.md), for a trailing `*` only.

- A `case:` value that ends with `*`, with 1 or more characters before it, binds each case of the reports whose name starts with the text before the `*`. A value with no `*` at its end, and `*` alone, stay exact: no existing tag binds another case. A wildcard that binds no case gives `no-case`.
- A case with the `file` of another file is no case of the tag. Each other case follows the identity rule of this ADR: a case that no full field ties to the test file is a weak link (SD621), and a weak case that failed fails the tag, as for an exact name.
- A case of another test of the tag file is weak (`not-unique`): its name is the name of that test, or a row of it (the name before a row tail or a `/`, or a title that a template of that test makes). The test under the tag is no other test.

### 2026-11-30: SD624 for a failed bound case (0.8.2)

Status: accepted under the owner's word of 2026-11-30 for the 2 amendments of the change `gate-holes`.

This amends "Neutral: no new code, reason, key or JSON field" of "Consequences", for the code SD624 only. A failed bound case gave the warning SD616, so a failed test could reach `master`.

- SD624 (`requirement-failed`) replaces SD616 for a tag that has a failed case, also under a second name or in another file. It adds no reason, key or JSON field. A skipped case, a tag whose failed cases each share their name in one report with a case that did not fail and that the report does not tell apart, and each reason of a tag with no bound case stay SD616. A failed row or subtest gives SD624. A `verified-by` clears SD624.
- SD624 is in the group `reports`: off in `lite`, an error in `standard` and `strict`. The owner ordered this error, a named exception to the default of [ADR 0003](0003-distribution.md) for a new rule. A rule for the group or the code sets it down.
- SD624 is no state code. In the diff mode, and at step 5 of `finish`, it counts only where the requirement is added, changed or made eligible (its document turns active, or it loses its `verified-by`), or the diff touches the file of the tag or of a failed case, or a change of `spec-dna.toml` raises it or changes the files that it reads.
