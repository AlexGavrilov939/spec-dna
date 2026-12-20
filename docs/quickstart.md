# Quickstart: your first change

This page takes you from nothing to 1 finished change, and you type each file yourself, so you need no coding agent.

You need git with your `user.name` and `user.email` set. `init` makes that e-mail address the approver of the project.

## Install

On macOS and Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/AlexGavrilov939/spec-dna/master/install.sh | sh
```

[Install](install.md) gives Windows, the steps by hand, the build from source and the uninstall.

## A scratch repository

Make a new repository with 1 file of code, so that nothing of your own work is in the way:

```sh
mkdir first-change && cd first-change
git init -b main
mkdir -p src tests
printf 'def close_valve(bed):\n    bed.valve_open = False\n' > src/valves.py
git add -A
git commit -m "feat: close a valve"
```

## Start

In a terminal, `init` asks its questions: press Enter to keep each detected value, and answer `y` at the end. With no terminal, as when a script or an agent runs it, it takes each default and writes at once, and `spec-dna init --dry-run` shows the files first.

```sh
spec-dna init
spec-dna check
git add spec-dna.toml AGENTS.md CLAUDE.md REVIEW.md .claude evals
git commit -m "build: adopt spec-dna"
```

`init` writes `spec-dna.toml`, one line in `AGENTS.md`, 2 lines in `CLAUDE.md`, `REVIEW.md`, a folder `evals/` and, in `.claude/`, settings with hooks, skills and agents. Its agent `Explore` replaces the built-in agent of that name in Claude Code. [Uninstall](install.md#uninstall) gives the steps to remove them. `init` also prints notes, for example about `CODEOWNERS`, and this page needs none of them.

`check` finds no document and no error. A new repository has no remote, so `check` also says that it found no base for the change checks. The steps below give the base with `--base main`.

## 1. Say what you want

A change starts with an intent. Its `class` is `routine` or `higher-risk`, and a small fix needs no intent. [Choose the class](guides/change.md#choose-the-class) says which one fits. Make a branch, and let `new` write the intent from its template:

```sh
git switch -c plan-timeout
spec-dna new intent sensor-timeout
```

Then put your own text into the file:

```sh
cat > docs/intent/sensor-timeout/intent.md <<'EOF_INTENT'
---
status: draft
class: routine
---
# Sensor timeout

## Intent

When a sensor gives no value, the controller closes the valve. The gardener loses no water.

## Why now

A silent sensor left a valve open all night.

## Out of scope

- An alarm for the gardener.
EOF_INTENT
git add -A
git commit -m "docs: propose sensor-timeout"
```

You approve the intent. `approve` sets its status and commits that file alone:

```console
$ spec-dna approve sensor-timeout intent
...
approved docs/intent/sensor-timeout/intent.md in abbcacb11184 (author dana@example.org) on branch `plan-timeout`
```

The commit id and the address in your output are your own.

## 2. Say what changes

A spec lists the requirements that the change adds, changes or removes. A line names a requirement as `requirements/<file>#<name>`. A `routine` change can skip the spec. This page writes one, so that you can see `finish` write the requirement into `docs/`.

```sh
spec-dna new spec sensor-timeout
cat > docs/intent/sensor-timeout/spec.md <<'EOF_SPEC'
---
status: draft
---
# Sensor timeout

## Delta

- ADD requirements/valves#sensor-timeout: When a sensor gives no value for 60 seconds, the controller SHALL close the valve of its bed. The check is in `src/valves.py`.

## Interfaces

None.

## Decisions

None.

## Concerns

None.

## Open questions

None.
EOF_SPEC
git add -A
git commit -m "docs: specify sensor-timeout"
spec-dna approve sensor-timeout spec
```

## 3. Plan the work

The plan lists the files that the change edits and the tasks. Code in these files needs an approved plan first.

```sh
spec-dna new plan sensor-timeout
cat > docs/intent/sensor-timeout/plan.md <<'EOF_PLAN'
---
status: draft
---
# Sensor timeout

## Files

- `src/valves.py` The timeout closes the valve.
- `tests/test_valves.py` The test of the timeout.
- `docs/requirements/valves.md` `finish` writes the requirement here.

## Order

- [ ] t1: Close the valve on a timeout, with its test. Files: `src/valves.py`, `tests/test_valves.py`. Verify: the test passes.

## Risks

- A slow sensor closes a valve that must stay open.

## Proof

The test `test_timeout_closes_the_valve` covers `requirements/valves#sensor-timeout`.
EOF_PLAN
git add -A
git commit -m "docs: plan sensor-timeout"
spec-dna approve sensor-timeout plan
```

The intent, the spec and the plan are the first pull request. Check the branch against `main`, then merge it. On a code host, you open and merge the pull request.

```console
$ spec-dna check --base main
spec-dna check: 3 documents; 0 new errors and 0 new warnings against ad6fb23253ca (0 errors and 0 warnings in total)
```

```sh
git switch main
git merge --no-ff -m "docs: plan sensor-timeout (#1)" plan-timeout
```

## 4. Write the code and its test

Start the second branch. Write the code, and a test with a `covers:` tag that names the requirement. The body of this test is `pass`, so that the page needs no test runner:

```sh
git switch -c build-timeout
printf '\n\ndef on_timeout(bed):\n    close_valve(bed)\n' >> src/valves.py
cat > tests/test_valves.py <<'EOF_TEST'
# covers: requirements/valves#sensor-timeout
def test_timeout_closes_the_valve():
    pass
EOF_TEST
git add -A
git commit -m "feat: close the valve on a sensor timeout"
```

spec-dna records the tag and does not run the test. With `reports = []`, the default, `finish` reads no result, so run your tests yourself. With [test reports](guides/test-reports.md), `finish` stops on a failed or missing test.

`next` says what is open, and `finish` stops while the task has no tick. A `[skill: ...]` names the text that a coding agent loads for the step, and `spec-dna skill show execute` prints it:

```console
$ spec-dna next sensor-timeout --base main
change sensor-timeout (routine), stage build
base 1f4e6f18951e
[x] the intent is accepted [skill: brainstorm]
[x] the plan is approved [skill: write-plan]
[ ] tasks of `Order`: 0 of 1 done [skill: execute]
[ ] task t1: Close the valve on a timeout, with its test. Files: `src/valves.py`, `tests/test_valves.py`. Verify: the test passes [skill: execute]

$ spec-dna finish sensor-timeout --base main
spec-dna: finish `sensor-timeout` stopped at step 0: 1 open task(s) in `Order` of `plan.md` (t1: Close the valve on a timeout, with its test); do each task, or close it with a reason in `Skip:`; nothing changed
```

The work of `t1` is done, so tick its box in the plan:

```sh
perl -pi -e 's/^- \[ \] t1/- [x] t1/' docs/intent/sensor-timeout/plan.md
git commit -am "docs: close t1"
```

## 5. Finish the change

`finish` writes the requirement into `docs/requirements/`, deletes the folder of the change and stages both. You commit.

```console
$ spec-dna finish sensor-timeout --base main
wrote docs/requirements/valves.md
removed docs/intent/sensor-timeout/intent.md
removed docs/intent/sensor-timeout/plan.md
removed docs/intent/sensor-timeout/spec.md
...
```

The last line of the real output, `note: list the lessons of this change for the person`, is for a coding agent. By hand, you can ignore it.

```sh
git commit -m "docs: finish sensor-timeout"
spec-dna check --base main
git switch main
git merge --no-ff -m "feat: close the valve on a sensor timeout (#2)" build-timeout
```

## What you have now

The working documents are gone, and the requirement is the current truth. `show` prints it with its hash and its test:

```console
$ spec-dna show requirements/valves
...
- **sensor-timeout**: When a sensor gives no value for 60 seconds, the controller SHALL close the valve of its bed. The check is in `src/valves.py`.

<!-- evidence -->
- requirements/valves#sensor-timeout: tests/test_valves.py:1 [test test_timeout_closes_the_valve]
```

git keeps the history of the change, and `spec-dna log` lists it.

## Other tasks

### CI

[The gate in CI](guides/ci.md) gives the job that runs `check` on each pull request.

### Upgrade

[Upgrade spec-dna](guides/upgrade.md) moves a project to a new version.

### Keep 2 versions

[Keep 2 versions](guides/upgrade.md#keep-2-versions) lets one branch keep an older version.

Next: [Adopt spec-dna in an existing repository](guides/existing-repo.md).
