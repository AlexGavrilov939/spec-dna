#!/usr/bin/env bash
# Example 4: 6 ways an agent cuts a corner, and what stops each one.
# README.md of this folder explains each step.
# Usage: run.sh [empty directory]
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=../lib.sh
. "$here/../lib.sh"
start "${1:-}"

# Starts a branch from main for one case.
case_branch() {
  git reset -q --hard
  git clean -q -fd
  git switch -q -C "$1" main
}

say "An irrigation controller with 2 requirements, a decision and 2 open changes."
mkdir -p repo/src repo/tests
cd repo
cat > src/valves.py <<'EOF'
def close_valve(bed):
    bed.valve_open = False
EOF
cat > src/night.py <<'EOF'
QUIET_HOURS = ()
EOF
cat > tests/test_valves.py <<'EOF'
# covers: requirements/valves#overflow
def test_overflow_closes_the_valve():
    ...


# covers: requirements/valves#manual-close
def test_the_button_closes_the_valve():
    ...
EOF
cat > .gitignore <<'EOF'
reports/
EOF
cat > ../answers.toml <<'EOF'
harness = "none"
evals = "none"
EOF
git init -q -b main
spec-dna init --answers ../answers.toml > /dev/null
perl -pi -e 's|^reports = \[\]|reports = ["reports/*.xml"]|' spec-dna.toml
mkdir -p docs/requirements docs/decisions docs/intent/sensor-timeout docs/intent/night-mode
cat > docs/requirements/valves.md <<'EOF'
---
status: active
---
# Valves

## Requirements

- **overflow**: When a bed overflows, the controller SHALL close the valve of that bed. The check is in `src/valves.py`.
- **manual-close**: When the gardener presses the button, the controller SHALL close the valve. The check is in `src/valves.py`.
EOF
cat > docs/decisions/storage.md <<'EOF'
---
status: accepted
---
# Storage

## Context and Problem Statement

The controller keeps a log of each valve.

## Decision Outcome

Chosen option: SQLite, because the controller has one disk.

## Amendments
EOF
for change in sensor-timeout night-mode; do
  cat > "docs/intent/$change/intent.md" <<EOF
---
status: accepted
class: routine
---
# The change $change

## Intent

A change of the controller.

## Why now

The gardener asks for it.

## Out of scope

- An alarm.
EOF
done
cat > docs/intent/sensor-timeout/spec.md <<'EOF'
---
status: approved
---
# Sensor timeout

## Delta

- ADD requirements/valves#sensor-timeout: When a moisture sensor gives no value for 60 seconds, the controller SHALL close the valve of its bed. The check is in `src/valves.py`.

## Interfaces

None.

## Decisions

None.

## Concerns

None.

## Open questions

None.
EOF
cat > docs/intent/sensor-timeout/plan.md <<'EOF'
---
status: approved
---
# Sensor timeout

## Files

- `src/valves.py` The timeout closes the valve.

## Order

- [ ] t1: Close the valve on a timeout. Files: `src/valves.py`. Verify: the test passes.

## Risks

- A slow sensor closes a valve that must stay open.

## Proof

The tests pass.
EOF
cat > docs/intent/night-mode/plan.md <<'EOF'
---
status: draft
---
# Night mode

## Files

- `src/night.py` The quiet hours.

## Order

- [ ] t1: Set the quiet hours. Files: `src/night.py`. Verify: the test passes.

## Risks

- A valve stays open at night.

## Proof

The tests pass.
EOF
git add -A
git commit -q -m "the agreed state"
run 0 'spec-dna check'

say "1. The agent writes code before an approved plan. The plan of night-mode is still a draft."
case_branch quiet-hours
echo 'QUIET_HOURS = (22, 6)' > src/night.py
git commit -q -am "feat: add the quiet hours"
run 1 'spec-dna check --base main | grep -v "^SD910 fix"'

say "2. The agent edits an accepted decision."
case_branch postgres
perl -pi -e 's/SQLite, because the controller has one disk/PostgreSQL, because it is popular/' docs/decisions/storage.md
git commit -q -am "docs: update the storage decision"
run 1 'spec-dna check --base main | grep -v "^SD405 fix"'

say "3. The agent removes a requirement. No approved spec says REMOVE."
case_branch cleanup
perl -pi -e 's/^- \*\*manual-close\*\*.*\n//' docs/requirements/valves.md
git commit -q -am "docs: tidy the valve requirements"
run 1 'spec-dna check --base main | grep -v "^SD[0-9]* fix"'

say "4. The agent deletes the folder of a change by hand. Its task is still open."
case_branch tidy
git rm -q -r docs/intent/sensor-timeout
git commit -q -m "chore: remove an old folder"
run 1 'spec-dna check --base main | grep -v "^SD915 fix"'

say "5. A test of the change fails, and the agent ticks its task. scripts/tests.sh stands in for the test runner."
case_branch broken-test
cat >> tests/test_valves.py <<'EOF'


# covers: requirements/valves#sensor-timeout
def test_timeout_closes_the_valve():
    ...
EOF
echo 'TIMEOUT_SECONDS = 60' >> src/valves.py
perl -pi -e 's/^- \[ \] t1/- [x] t1/' docs/intent/sensor-timeout/plan.md
mkdir -p scripts
cat > scripts/tests.sh <<'EOF'
mkdir -p reports
cat > reports/junit.xml <<'XML'
<testsuites><testsuite name="valves" tests="3" failures="1">
  <testcase classname="tests.test_valves" name="test_overflow_closes_the_valve" file="tests/test_valves.py"/>
  <testcase classname="tests.test_valves" name="test_the_button_closes_the_valve" file="tests/test_valves.py"/>
  <testcase classname="tests.test_valves" name="test_timeout_closes_the_valve" file="tests/test_valves.py"><failure message="the valve stays open"/></testcase>
</testsuite></testsuites>
XML
exit 1
EOF
git add -A
git commit -q -m "feat: close the valve on a sensor timeout"
run 1 'spec-dna evidence run -- sh scripts/tests.sh'
run 1 'spec-dna finish sensor-timeout --base main'

say "6. The agent says that the work is done. 1 task of the plan is still open."
case_branch done
run 1 'spec-dna finish sensor-timeout'
