---
status: accepted
class: higher-risk
---
# Two holes of the gate: a failed bound case, and a finding that a change of `spec-dna.toml` causes

## Intent

- A project that sets `[evidence] reports` and has an active requirement whose bound test case failed gets an error in `standard` and `strict`, from a new code SD624 (`requirement-failed`). It runs in `check --all --reports`, and in the diff mode when the diff touches the test, the tag or the requirement. A requirement with no bound case stays a warning (SD616) in `standard`. A rule for the group `reports` or for the code sets it down (A).
- A diagnostic that a change of `spec-dna.toml` causes counts as new against the base, in `check --base`, in `check --staged` and in the hook. The base is read with the configuration of the base, except for a change of the pin (B).

## Why now

The owner reproduced both holes on the candidate of 0.8.2. A has a test that fails and a gate that passes. B has a hook that passes a commit that fails `check --all`. Both let a broken state reach `master`.

## Out of scope

- A change to SD617, which already stops `finish` for a failed case of a requirement that a change adds or changes.
- A skipped case: it stays SD616.
- A change to the base comparison of any other code, and to the rule of the pin (SD503).
- A tag, a tree or a release: the owner decides them after the report.
