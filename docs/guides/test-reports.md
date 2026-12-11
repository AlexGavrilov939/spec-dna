# Turn test reports on

With test reports, a `covers:` tag proves a requirement only when its test case passed. This page gives the order of the steps for a project that has tags.

1. Read what changes: [Test reports](../test-report.md).
2. Add the tags and the CI step with the key off, in pull request 1 ([Turn the reports on in 2 pull requests](change.md#turn-the-reports-on-in-2-pull-requests)).
3. Test the bind on your machine: add `[evidence] reports`, run the test step of pull request 1, then run `spec-dna check --reports`. Do not commit the key.
4. Set `[evidence] reports` in pull request 2, which holds nothing else.
5. Fix each code that the pull request gives ([Diagnostics](../diagnostics.md)). If you cannot, revert the line of the key.

In the profiles `standard` and `strict`, a failed test case that binds to a tag is an error (SD624). `lite` turns the codes of the reports off. [Proof levels](../test-report.md#proof-levels-and-the-proof-debt) gives what a project can require more.
