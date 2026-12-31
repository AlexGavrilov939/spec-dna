# Test reports: make a test the proof

This page lets you turn test reports on, so that a `covers:` tag proves a requirement only when its test case passed.

With no report, a `covers:` tag is a claim of its author. With reports, a failed, skipped or missing test case cannot count as proof. This page gives the order of the steps for a project that has tags.

1. Read what changes: [Test reports](../test-report.md).
2. Add the tags and the CI step with the key off, in pull request 1 ([Turn the reports on in 2 pull requests](#turn-the-reports-on-in-2-pull-requests)).
3. Test the bind on your machine: add `[evidence] reports`, run the test step of pull request 1, then run `spec-dna check --reports`. Do not commit the key.
4. Set `[evidence] reports` in pull request 2, which holds nothing else.
5. Fix each code that the pull request gives ([Diagnostics](../diagnostics.md)). If you cannot, revert the line of the key.

In the profiles `standard` and `strict`, a failed test case that binds to a tag is an error (SD624). `lite` turns the codes of the reports off. [Proof levels](../test-report.md#proof-levels-and-the-proof-debt) gives what a project can require more.

## Test reports in CI

A tag is a claim of the author. With `[evidence] reports`, a tag proves a requirement only when a test case that binds to it passed ([Test reports](../test-report.md)). `init` writes `reports = []` and no `--reports`, because its CI job runs no tests and does not know your test command. To use the reports, make 3 steps:

1. Set the globs of the report files of your runner in `spec-dna.toml`, for example `reports = ["target/nextest/ci/junit.xml"]`. Do this in a pull request of its own ([Turn the reports on in 2 pull requests](#turn-the-reports-on-in-2-pull-requests)). Add the folder of the reports to `.gitignore`. A report that git tracks gives SD615.
2. In the CI job, run the tests with `spec-dna evidence run -- <test command>`. It runs the tests, and it stamps each report that the run wrote. The stamp binds the report to the code tree and to the run. As an alternative, run the tests so that they write the report. Then run `spec-dna evidence stamp` in the same job. That stamp binds the report to the code tree only, and `check --reports` warns (SD622) where the report looks older than the code tree.
3. Run `spec-dna check --reports --base origin/HEAD` after the stamp. A skipped test, a failed test and a tag that binds to no test case now give SD617 when the pull request finishes the change.

```sh
# the runner writes the JUnit XML report, and spec-dna stamps it
spec-dna evidence run -- cargo nextest run --profile ci
spec-dna check --reports --base origin/HEAD
```

Run the same 2 commands on your machine before `finish`: the tests with `spec-dna evidence run`, then the check. Stage new files with `git add` first, because an untracked file is not in the code tree.

`finish` reads the reports when the key is set. It stops at step 5 in these cases:

- a report is missing, stale or unreadable (SD613 to SD615);
- a tag has no passed test case (SD617).

A change of code after the stamp makes the report stale (SD614). A change of Markdown does not. The hook `check --staged` needs no report.

With more than one test suite, one edit makes each report stale. To limit this, give each report the paths that it depends on with a table `[[evidence.scope]]` ([The table `[[evidence.scope]]`](../config.md#the-table-evidencescope)). The stamp of such a report then goes stale only for a change in those paths, so you can run only the suites whose paths changed. Put the tests of the suite in `paths`, because spec-dna does not check that they are there. A report that no table matches keeps the whole tree. A glob of `paths` that matches no path gets a warning when you stamp. A glob that starts with `./` never matches, and braces are plain characters, so `{a,b}` does not mean "a or b".

A runner with no JUnit output can write the line format. The first line is `spec-dna-report 1`. After it comes one line `pass`, `fail` or `skip`, a tab, a path or `-`, a tab and the name of the case.

Put the tag in a comment on the line above the test, or above its decorators. A tag binds to the test directly below it ([How a tag binds to a test case](../test-report.md#how-a-tag-binds-to-a-test-case)). If a layout does not allow this, add the whole name of the case to the tag: `// covers: requirements/valves/closing#sensor-timeout case:closes_on_timeout`. A pre-commit hook that runs the tests needs `spec-dna evidence run` or `spec-dna evidence stamp` in its entry ([A hook that runs the tests](../test-report.md#a-hook-that-runs-the-tests)).

### A test that writes no report

A test can run outside the runner, for example a shell test. No report names its file, so its `covers:` tag binds no case. If another tag proves the requirement, 0.10.3 gives no finding for this tag. Only `show <id> --reports` (`[unbound: no-test]`) and the field `binds` of `check --reports --json` list it. With the key set, `check --reports` now gives the warning SD626 for the file. The message names the file and the requirement ids. `finish` prints it as a note. It stops only where a rule makes SD626 an error. The rule `reports = "error"` also covers SD626, and 0.10.3 accepts that rule, so a tree that was clean with it can get a new error in `check --reports` and in `finish`. Use one of these 2 fixes:

- Make the test write a report that `[evidence] reports` matches, with the path of the file in each case. The line format does this: `pass`, a tab, the path of the file, a tab and the name of the case. A shell file has no test that spec-dna reads, so also add `case:"<name>"` to the tag, with the name of the case, for example `# covers: requirements/valves#close case:"valve"`. Then `show <id> --reports` gives `[passed valve]` for the tag. Without `case:`, the tag stays unbound (`no-test`) although a report names the file. SD626 is then silent, and SD616 or SD617 speak only where the requirement has no other proof.
- Add `<!-- verified-by: <path> -->` to the requirement, and remove the tag. A `verified-by` is a check by a person, so no report applies to it.

[SD626](../diagnostics.md#test-reports-sd613-to-sd617-and-sd621-to-sd624) gives the rule, and the case where a report names the file and no case binds to the tag.

## Turn the reports on in 2 pull requests

SD503 counts `spec-dna.toml` with each other file ([Files that SD503 counts](../diagnostics.md#files-that-sd503-counts)). Thus the key `[evidence] reports` needs a pull request of its own. If one pull request holds the key and the tags or the CI job, `check` reports the error SD503, with `--reports` and without it. Use 2 pull requests, and merge the first before the second.

Pull request 1 holds the tags and the seam, with the reports off:

1. Add the `covers:` tags ([How a tag binds to a test case](../test-report.md#how-a-tag-binds-to-a-test-case)). Without the key, a tag alone is evidence.
2. Add the folder of the reports to `.gitignore`.
3. Use the CI step below. It runs the test command, and the command writes the report.

```sh
spec-dna evidence run -- <test command that writes the report>
```

While `[evidence] reports` is absent or empty, `evidence run` runs the test command, stamps nothing, warns and exits with the code of the command ([evidence run](../commands.md#evidence-run)). Thus the step needs no guard, and pull request 2 does not edit it.

`evidence stamp` runs no program, so it stops with exit code 3 while the key is absent or empty. Its message names a guard and links to this section. A step that uses `evidence stamp` needs the guard until pull request 2:

```sh
<test command that writes the report>
if grep -q '^reports *= *\[ *"' spec-dna.toml; then spec-dna evidence stamp; fi
```

The `grep` reads a list on one line, with double quotes. With another form, the step makes no stamp, and the check of pull request 2 then reports SD613 to SD615.

Pull request 1 proves 2 facts. `check` passes with the tags, and the CI job writes the report. It does not prove the bind of the tags: `check --reports` changes nothing while the key is absent. To test the bind before pull request 2, add the key to `spec-dna.toml` on your machine. Then run the step, and run `spec-dna check --reports`. Do not commit the key.

Pull request 2 holds the key and nothing else.

Set `reports` to the globs of the report files, for example `reports = ["reports/*.xml"]`. The CI job of pull request 2 runs the step of pull request 1 with the key on, then `spec-dna check --reports --base origin/HEAD`. `check` reads the base with the configuration of the base, so each finding of the reports is new ([commands](../commands.md#check)). The pull request fails for a missing report (SD613), a tag with no passed case (SD616 or SD617) and a failed case (SD624). It proves that the tags, the seam and the key work together. If it fails, revert the one line of the key.

SD503 does not count some paths, for example `.pre-commit-config.yaml` ([Files that SD503 counts](../diagnostics.md#files-that-sd503-counts)). Pull request 2 can hold such a file. A hook that runs `evidence run` can come in either pull request.

### A project whose reports are on the machine of a person

Some projects run no tests in CI. The tests run on the machine of a person, and the report is there. In this case, CI runs `spec-dna check` with no `--reports`, because CI has no report. The call goes into the wrapper of the tests, for example a `make` target. The line of the recipe needs no guard:

```sh
spec-dna evidence run -- <test command that writes the report>
```

1. Pull request 1 holds the tags, the folder of the reports in `.gitignore` and the target. While the key is absent, `make test` runs the test command, warns and keeps its exit code, and `check` passes with no `--reports`.
2. Pull request 2 holds the key alone. CI still passes: its `check` has no `--reports`, and it needs no report. After that, `make test` runs the test command with `spec-dna evidence run`, so the report gets its stamp.
3. Before you merge pull request 2, run `make test` on your machine with the key set. Then run `spec-dna check --reports --base origin/HEAD`. Without `make test`, the check gives SD613, because the report of a plain run has no stamp.

`finish` reads the reports when the key is set. The person who runs `finish` first runs `make test`, then `spec-dna check --reports`. With no report, or with a report that has no stamp, `finish` stops at step 5 (SD613) and changes nothing. A report of an older run gives SD614 in the same way. After `make test`, `finish` passes.

### A change in flight

A branch that does not have the key keeps the rules of the tags alone. Its test command writes a report with no stamp, and `check` reads no report. If the owner merges pull request 2 while the branch is open, make these steps in the branch:

1. Merge the base into the branch, for example `git merge origin/main`.
2. Run the tests with `evidence run`, or with the wrapper of the project (`make test`).
3. Run `spec-dna check --reports --base origin/HEAD`, then `spec-dna finish <slug>`.

Until step 2, `check --reports` gives SD613 for a report that has no stamp, and `finish` stops at step 5. An acceptance record that an acceptor wrote before the merge stays fresh. The merge brings the key only, and the key is in no path that the record lists. A report that git tracks gives SD615, so keep the folder of the reports in `.gitignore`. If a commit of the base edits a path that the record lists, the record is stale (SD929): accept again.

Next: [Accept a change](acceptance.md).
