---
status: accepted
class: higher-risk
---
# A failed row of a parameterised test is an error: SD624

## Intent

- A failed case that a `covers:` tag binds gives the error SD624 also when the set of the tag has more than 1 case: the rows of a parameterised test (`test_close[2]`) and the subtests of a Go test. SD616 stays only when each failed case of the set has a case of one report with the same name that did not fail, because then the report does not tell which test failed.

## Why now

The final check of 0.8.2 found that a failed row of a parameterised test still gave only the warning SD616 in `standard`, while a failed single test gave SD624. The rule "a shared set stays SD616" of the change `gate-holes` read each set of 2 or more cases as shared. The CHANGELOG, ADR 0034 and the note of `upgrade` promise the error for a failed bound case.

## Out of scope

- A change to a skipped case, a weak bind (SD621) or the other reasons of SD616.
- A change to the diff mode and to the touch rule of SD624.
- A tag, a version or a release: the owner decides them.
