---
status: accepted
class: higher-risk
---
# `context` for a source file serves the summaries on a real layout

## Intent

`context --path <source file>` serves summaries on the layout of a real project. A requirement document states behavior and cites no source path. The link from code to a requirement is the `covers:` tag in a test file of the same package. For a request with a code path, no document target and no `--query`, the tier `summary` is filled by the first of 4 rules that gives a result, and the output says which rule applied:

1. Explicit: a summary whose `applies-to` matches the path.
2. Through evidence: the requirements that the `covers:` tags under the nearest directory of the path name, then the summaries that rest on them.
3. Through citation: the rule of part B.
4. Fallback: the heads of `product` and `system`, and one line for each area summary.

Then the chain of the summaries that rest on the chosen ones, within the share of the tier. `check` warns for an `applies-to` of a summary that matches no file (SD648).

## Why now

The owner ran the release candidate 165a1d9 on a real project. For every source file that the owner tried, `context --path` gave the tiers `rule`, `cites` and `more`, and no summary. The output was the output of 0.8.0. The fix of part B serves a summary only when a document under it cites the file, and on the real layout no requirement document does. The `applies-to` of a summary has no effect on `context`.

## Out of scope

- A request with a document target, or with `--query`: it keeps the rules of ADR 0028 and ADR 0035.
- The requirement sections of the tests near the file as sections of the tier `cites`. The change serves summaries only.
- The fill order of the tier for rules 1 to 3, the floor and the share: they stay as in ADR 0035.
- A tag, a tree or a release: the owner decides them after the report.
