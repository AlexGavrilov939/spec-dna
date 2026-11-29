---
status: accepted
class: higher-risk
---
# Two findings of `check`: a summary with no pin, and a tag above a group

## Intent

`check` gives a warning for each roll-up summary that has no pin and an empty frontier, also when every requirement under it is a draft, and the message gives the reason (SD649, #151). With `[evidence] reports`, `check --reports` gives a warning for each `covers:` tag above a group (`describe`, `context`, `suite` or `class`) that binds no test case, also when its requirement has other proof, and the message names the group and the fix (SD623, #152). Both codes are off in `lite` and warnings in `standard` and `strict`. The tag above a group still binds no case: the rule of [ADR 0024](../../adr/0024-test-report-as-evidence.md) stays. [The design of 0.8.2](../../design/0.8.2.md) (D106 and the item 4 section) gives the rules.

## Why now

0.8.1 states both limits in its release notes. A summary that is empty for `context` is invisible, and a group tag looks as if all tests of the group count.

## Out of scope

- A bind of a group tag to the cases of the group (option (a) of Q13 of the design). It needs an ADR change that the owner has not given.
- A change to SD642 and SD646, which report the other cases of a summary with no pin.
- A tag, a tree or a release: the owner decides them after the report.
