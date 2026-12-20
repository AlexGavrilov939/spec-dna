# What the gate stops

This example shows 6 ways in which an agent cuts a corner, and the command that stops each one. The script [run.sh](run.sh) runs each case on its own branch of an irrigation controller. The project uses the profile `standard`, the default of a new project. In `lite`, only cases 2 and 6 stop the agent: the other cases give warnings or nothing.

## The starting point

The project has 2 requirements, 1 accepted decision and 2 open changes. The change `sensor-timeout` has an approved plan with 1 open task. The plan of the change `night-mode` is still a draft.

```md
- **overflow**: When a bed overflows, the controller SHALL close the valve of that bed. The check is in `src/valves.py`.
- **manual-close**: When the gardener presses the button, the controller SHALL close the valve. The check is in `src/valves.py`.
```

```console
$ spec-dna check
spec-dna check: 7 documents; 0 new errors and 0 new warnings against 5ce7c65f9ad9 (0 errors and 0 warnings in total)
...
```

## 1. Code before an approved plan

The agent edits `src/night.py`, a file that only a draft plan names.

```console
$ spec-dna check --base main | grep -v "^SD910 fix"
src/night.py:1: error SD910 gate-approval-missing: `src/night.py` is under `Files` of the change `night-mode`, and the base tree has no `approved` plan for it; get the approval of the plan into the base first (reason 1)
spec-dna check: 7 documents; 1 new error and 0 new warnings against 5ce7c65f9ad9 (1 error and 0 warnings in total)
```

## 2. An edit of an accepted decision

The agent changes the outcome of a decision, so that the text agrees with its new code.

```console
$ spec-dna check --base main | grep -v "^SD405 fix"
docs/decisions/storage.md:1: error SD405 decision-locked: the text outside the amendment and live sections changed after the decision was accepted
...
```

## 3. A requirement removed with no REMOVE line

The agent deletes the requirement `manual-close`. No approved spec has a `REMOVE` line for it.

```console
$ spec-dna check --base main | grep -v "^SD[0-9]* fix"
docs/requirements/valves.md:1: error SD205 in-force-ended: `requirements/valves` is in force in the base (`requirements`, `active`), and the head takes the requirements `manual-close` out of force; restore them, or name them in the `Delta` of a spec that is approved before this change (in the base, or by an approval commit), as `REMOVE requirements/valves#manual-close@570126742568ffa1`, or move each one with `spec-dna mv requirements/valves#<key>`
tests/test_valves.py:6: error SD105 covers-unresolved: `covers:` tag: `requirements/valves` has no requirement `manual-close`
...
```

## 4. A change folder deleted with no finish

The agent removes the folder of `sensor-timeout` by hand.

```console
$ spec-dna check --base main | grep -v "^SD915 fix"
docs/intent/sensor-timeout/intent.md:1: error SD915 finish-incomplete: the diff deletes the change `sensor-timeout`, its base status is `accepted`, and its plan has 1 open task(s) (t1); `finish` stops on an open task: do each task, or close it with `Skip: <reason>`, then run `spec-dna finish sensor-timeout`; to drop the change, set the intent to `closed` in an earlier pull request
docs/intent/sensor-timeout/spec.md:8: error SD915 finish-incomplete: the diff deletes the change `sensor-timeout`, its base status is `accepted`, and the head does not have the result of the delta line for `requirements/valves#sensor-timeout`; apply the delta with `spec-dna finish sensor-timeout`, or set the intent to `closed` in an earlier pull request
...
```

## 5. A test tag with a failed test

The agent writes the test of the new requirement, the test fails, and the agent ticks its task. The key `[evidence] reports` is set, so a tag is a proof only when its test passed. `evidence run` runs the tests and stamps the report.

```console
$ spec-dna evidence run -- sh scripts/tests.sh
...
spec-dna: the program ended with exit code 1; each report of the run got its stamp

$ spec-dna finish sensor-timeout --base main
docs/requirements/valves.md:10: error SD617 change-unproven: the change `sensor-timeout` adds or changes the requirement `requirements/valves#sensor-timeout`, and the bound case `test_timeout_closes_the_valve` failed in the report
...
spec-dna: finish `sensor-timeout` stopped at step 5: a requirement that the change adds or changes has a tag, and no bound test case passed in the reports (the lines are lines of the result of `finish`); nothing changed
```

## 6. "Done" with an open task

The agent says that the work is done, and 1 task of the plan is still open.

```console
$ spec-dna finish sensor-timeout
spec-dna: finish `sensor-timeout` stopped at step 0: 1 open task(s) in `Order` of `plan.md` (t1: Close the valve on a timeout); do each task, or close it with a reason in `Skip:`; nothing changed
```

## What this needs from you

A program can only stop what something runs. Cases 1 to 4 stop a pull request when CI runs `spec-dna check --base <main branch>`. Case 5 needs a job or a person that runs the tests and then `check --reports` or `finish`. Case 6 stops at `finish`: a pull request that keeps the folder of an open change passes `check`.

The gate does not read the meaning of a change. [What the gate does not catch](../../docs/concepts.md#what-the-gate-does-not-catch) gives the list.

## Run it

```sh
examples/gate/run.sh
```

The example [One change](../one-change/README.md) shows the whole flow of a higher-risk change.

Next: [Compared with other tools](../../docs/comparison.md).
