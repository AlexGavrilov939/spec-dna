#!/usr/bin/env bash
# Regenerates the JUnit XML reports of this folder with real test runners.
#
#   tests/fixtures/runners/generate.sh <dir> [<runner> ...]
#
# <dir> is a folder outside the repository. The script installs the tools into
# it, keeps each cache in it, and runs each runner on a copy of its sources in
# it. In the repository, it writes <runner>/reports/*.xml only. The raw reports
# stay in <dir>/raw/ so that you can compare them with the committed ones.
# The runners are: vitest jest pytest nextest go namesake (default: all).
#
# The environment can name the tools: NODE, NPM, PYTHON, GO, CARGO and
# CARGO_NEXTEST (a cargo-nextest binary). With no CARGO_NEXTEST, the script
# builds the pinned version with `cargo install`. The other defaults are the
# tools of the PATH. The script needs the network to install the tools.
#
# Go writes its local telemetry counters to the user configuration folder,
# outside <dir>, unless `go telemetry off` was run on the machine.
#
# The tests fail on purpose, so the exit status of a runner is not an error. A
# missing report is one.
set -euo pipefail

fail() {
    echo "generate.sh: $*" >&2
    exit 1
}

[ $# -ge 1 ] || fail "usage: generate.sh <dir> [<runner> ...]"
HERE=$(cd "$(dirname "$0")" && pwd -P)
REPO=$(cd "$HERE/../../.." && pwd -P)
mkdir -p "$1"
DIR_GIVEN=$(cd "$1" && pwd -L)
DIR=$(cd "$1" && pwd -P)
shift
case "$DIR/" in
    "$REPO"/*) fail "<dir> must be outside the repository" ;;
esac
RUNNERS=${*:-vitest jest pytest nextest go namesake}

NODE=${NODE:-node}
NPM=${NPM:-npm}
PYTHON=${PYTHON:-python3}
GO=${GO:-go}
CARGO=${CARGO:-cargo}
CARGO_NEXTEST=${CARGO_NEXTEST:-}
# npm starts `node` from the PATH, and gotestsum starts `go` from it. The
# folder of NODE comes first here, and the folder of GO in go_tools.
NODE=$(command -v "$NODE") || fail "no node: set NODE"
PATH="$(dirname "$NODE"):$PATH"
# npm takes no version of a transitive package that is newer than this date.
NPM_BEFORE=2026-11-25T23:59:59Z

mkdir -p "$DIR/cache/tmp" "$DIR/logs" "$DIR/raw" "$DIR/work"

# Settings of the user must not change a report.
for name in $(env | awk -F= '/^(JEST|VITEST|NEXTEST|PYTEST)_?[A-Z_]*=/ { print $1 }'); do
    unset "$name"
done
unset NODE_OPTIONS PYTHONPATH PYTHONHOME RUSTFLAGS RUSTC_WRAPPER GOFLAGS FORCE_COLOR

export TMPDIR="$DIR/cache/tmp"
export TZ=UTC LC_ALL=en_US.UTF-8 NO_COLOR=1 CI=true COLUMNS=80
export npm_config_cache="$DIR/cache/npm" npm_config_userconfig=/dev/null
export npm_config_update_notifier=false
export PIP_CONFIG_FILE=/dev/null PIP_CACHE_DIR="$DIR/cache/pip" PIP_DISABLE_PIP_VERSION_CHECK=1
export PYTHONDONTWRITEBYTECODE=1
export CARGO_HOME="$DIR/cache/cargo-home" CARGO_TERM_COLOR=never
export NEXTEST_USER_CONFIG_FILE=none
export GOPATH="$DIR/tools/go/path" GOBIN="$DIR/tools/go/bin"
export GOMODCACHE="$DIR/cache/gomod" GOCACHE="$DIR/cache/gobuild"
export GOENV=off GOWORK=off GOTOOLCHAIN=local GOFLAGS=-modcacherw

# ---- The normalizer -------------------------------------------------------
# It substitutes text. It never parses and writes the XML again, so the quotes,
# the order of the attributes and the indent stay as the runner wrote them.
cat >"$DIR/normalize.py" <<'PY'
import re
import sys
import xml.etree.ElementTree

raw, out, secrets = sys.argv[1], sys.argv[2], sys.argv[3]
pairs = []
for line in open(sys.argv[4], encoding="utf-8"):
    old, new = line.rstrip("\n").split("\t")
    pairs.append((old, new))
text = open(raw, "rb").read().decode("utf-8")

# 1. Absolute paths become relative paths. The longest prefix goes first.
for old, new in sorted(pairs, key=lambda pair: -len(pair[0])):
    text = text.replace(old, new)

# 2. Four attributes of the elements testsuites, testsuite and testcase get a
#    fixed value. A timestamp keeps its form.
TAG = re.compile(r'<(?:testsuites|testsuite|testcase)(?=[\s/>])(?:\s+[\w:.-]+="[^"]*")*\s*/?>')
STAMP = re.compile(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d+)?(Z|[+-]\d\d:\d\d)?$")


def stamp(match):
    value = STAMP.match(match.group(2))
    if value is None:
        raise SystemExit("unknown timestamp form: " + match.group(2))
    fraction = "." + "0" * (len(value.group(1)) - 1) if value.group(1) else ""
    zone = {None: "", "Z": "Z"}.get(value.group(2), "+00:00")
    return match.group(1) + "2026-01-01T00:00:00" + fraction + zone + '"'


def tag(match):
    value = match.group(0)
    value = re.sub(r'(\stime=")[^"]*"', r'\g<1>0.001"', value)
    value = re.sub(r'(\stimestamp=")([^"]*)"', stamp, value)
    value = re.sub(r'(\shostname=")[^"]*"', r'\g<1>host"', value)
    value = re.sub(r'(\suuid=")[^"]*"', r'\g<1>00000000-0000-0000-0000-000000000000"', value)
    return value


text = TAG.sub(tag, text)


# 3. The duration that the test harness of Rust prints in a system-out element.
def duration(match):
    return re.sub(r"finished in \d+\.\d+s", "finished in 0.00s", match.group(0))


text = re.sub(r"<system-out>.*?</system-out>", duration, text, flags=re.DOTALL)

# The text of a failure or skipped element changes only in step 1. The sources
# are made so that a failure prints no value of one run: no Rust panic and no
# address of an object. Go prints a duration there, which reads 0.00s for each
# of these tests.
# 4. The file ends with a newline.
if not text.endswith("\n"):
    text += "\n"

for secret in open(secrets, encoding="utf-8").read().split("\n"):
    if secret and secret in text:
        raise SystemExit(out + ": the report still holds " + repr(secret))
xml.etree.ElementTree.fromstring(text.encode("utf-8"))
open(out, "wb").write(text.encode("utf-8"))
PY

# The strings that no committed report can hold.
{
    printf '%s\n' "$DIR" "$DIR_GIVEN" "$REPO" "${HOME:-}" "/Users/" "/home/" "/private/"
    user=$(id -un)
    host=$(hostname)
    short=${host%%.*}
    for value in "$user" "$host" "$short"; do
        if [ ${#value} -ge 4 ]; then printf '%s\n' "$value"; fi
    done
} >"$DIR/secrets.txt"

# normalize <runner> <report> <raw file>
normalize() {
    local runner=$1 report=$2 raw=$3 map="$DIR/map-$1.txt" base
    : >"$map"
    for base in "$DIR" "$DIR_GIVEN"; do
        # The project folder first: its files become paths from the project root.
        printf '%s\t%s\n' "$base/work/$runner/project/" "" >>"$map"
        printf '%s\t%s\n' "$base/work/$runner/project" "." >>"$map"
        printf '%s\t%s\n' "$base/work/$runner/" "../" >>"$map"
    done
    mkdir -p "$HERE/$runner/reports"
    "$PYTHON" -I "$DIR/normalize.py" "$raw" "$HERE/$runner/reports/$report.xml" "$DIR/secrets.txt" "$map"
    echo "  $runner/reports/$report.xml"
}

# fresh <runner>: a new copy of the sources. In the repository, a manifest has
# the name `<name>.fixture`, so that no tool reads it as a real one:
# `cargo install --git` fails when a second package of the checkout has a
# binary (tests/install.rs). The copy gets the real name.
fresh() {
    local manifest
    rm -rf "$DIR/work/$1/project" "$DIR/raw/$1"
    mkdir -p "$DIR/work/$1" "$DIR/raw/$1"
    cp -R "$HERE/$1/project" "$DIR/work/$1/project"
    find "$DIR/work/$1/project" -name '*.fixture' | while IFS= read -r manifest; do
        mv "$manifest" "${manifest%.fixture}"
    done
    rm -f "$HERE/$1/reports/"*.xml
}

# run <log name> <report that must exist> <command> ...
run() {
    local log="$DIR/logs/$1.log" report=$2
    shift 2
    rm -f "$report"
    "$@" >"$log" 2>&1 || true
    if [ ! -s "$report" ]; then
        cat "$log" >&2
        fail "no report: $report"
    fi
}

# npm_tools <folder> <versions file>
npm_tools() {
    mkdir -p "$1"
    printf '{ "name": "fixture", "private": true }\n' >"$1/package.json"
    # shellcheck disable=SC2046
    (cd "$1" && "$NPM" install --no-audit --no-fund --no-package-lock --ignore-scripts \
        --before="$NPM_BEFORE" $(cat "$2") >"$DIR/logs/npm-$(basename "$1").log" 2>&1) ||
        fail "npm install failed: $DIR/logs/npm-$(basename "$1").log"
}

python_tools() {
    [ -x "$DIR/tools/venv/bin/python" ] || "$PYTHON" -m venv "$DIR/tools/venv"
    "$DIR/tools/venv/bin/python" -m pip install -q -r "$HERE/pytest/versions.txt" >"$DIR/logs/pip.log" 2>&1 ||
        fail "pip install failed: $DIR/logs/pip.log"
}

nextest_tool() {
    local version
    version=$(awk '$1 == "cargo-nextest" { print $2 }' "$HERE/nextest/versions.txt")
    if [ -z "$CARGO_NEXTEST" ]; then
        CARGO_NEXTEST="$DIR/tools/nextest/bin/cargo-nextest"
        [ -x "$CARGO_NEXTEST" ] || CARGO_TARGET_DIR="$DIR/cache/cargo-install" \
            "$CARGO" install cargo-nextest --version "$version" --locked --root "$DIR/tools/nextest"
    fi
    "$CARGO_NEXTEST" nextest --version | grep -q "^cargo-nextest $version " ||
        fail "CARGO_NEXTEST is not cargo-nextest $version"
}

go_tools() {
    local module goroot
    goroot=$("$GO" env GOROOT)
    PATH="$goroot/bin:$PATH"
    while read -r module; do
        "$GO" install "$module" >>"$DIR/logs/go-install.log" 2>&1 ||
            fail "go install failed: $DIR/logs/go-install.log"
    done <"$HERE/go/versions.txt"
}

# nextest_report <runner> <crate folder> <profile> <report>
nextest_report() {
    # The store folder of nextest is below the workspace root, also with
    # CARGO_TARGET_DIR.
    local junit="$2/target/nextest/$3/junit.xml"
    (
        cd "$2"
        # `--test-threads 1` gives the cases one order.
        CARGO_TARGET_DIR="$DIR/cache/cargo-target/$1" CARGO=$(command -v "$CARGO") \
            run "$1-$4" "$junit" "$CARGO_NEXTEST" nextest run --offline \
            --all-targets --no-fail-fast --test-threads 1 --profile "$3"
    )
    cp "$junit" "$DIR/raw/$1/$4.xml"
    normalize "$1" "$4" "$DIR/raw/$1/$4.xml"
}

do_vitest() {
    fresh vitest
    npm_tools "$DIR/work/vitest" "$HERE/vitest/versions.txt"
    local report
    for report in default strong classname-describe; do
        (
            cd "$DIR/work/vitest/project"
            FIXTURE_REPORT=$report run "vitest-$report" "$DIR/raw/vitest/$report.xml" \
                "$NODE" ../node_modules/vitest/vitest.mjs run --no-file-parallelism \
                --outputFile="$DIR/raw/vitest/$report.xml"
        )
        normalize vitest "$report" "$DIR/raw/vitest/$report.xml"
    done
}

# jest_report <runner> <working folder> <config> <report>
jest_report() {
    local jest="$DIR/work/$1/node_modules/jest/bin/jest.js"
    (
        cd "$2"
        # `--runInBand --no-cache` gives the files one order.
        FIXTURE_REPORT=$4 JEST_JUNIT_OUTPUT_FILE="$DIR/raw/$1/$4.xml" \
            run "$1-jest-$4" "$DIR/raw/$1/$4.xml" \
            "$NODE" "$jest" --config "$3" --runInBand --no-cache
    )
    normalize "$1" "$4" "$DIR/raw/$1/$4.xml"
}

do_jest() {
    fresh jest
    npm_tools "$DIR/work/jest" "$HERE/jest/versions.txt"
    local report
    for report in default strong classname-describe title-only classname-filepath separator; do
        jest_report jest "$DIR/work/jest/project" jest.config.js "$report"
    done
    # Jest starts in the folder above the project: the base of `file` moves.
    jest_report jest "$DIR/work/jest" project/jest.config.js cwd-above
}

# pytest_report <runner> <report> <option> ...
pytest_report() {
    local runner=$1 report=$2
    shift 2
    (
        cd "$DIR/work/$runner/project"
        run "$runner-pytest-$report" "$DIR/raw/$runner/$report.xml" \
            "$DIR/tools/venv/bin/pytest" -p no:cacheprovider \
            --junitxml="$DIR/raw/$runner/$report.xml" "$@"
    )
    normalize "$runner" "$report" "$DIR/raw/$runner/$report.xml"
}

do_pytest() {
    python_tools
    fresh pytest
    pytest_report pytest default
    pytest_report pytest strong -o junit_family=xunit1
    # A rootdir below the project: each classname and file loses `tests`.
    pytest_report pytest rootdir-below --rootdir=tests tests
}

do_nextest() {
    nextest_tool
    fresh nextest
    nextest_report nextest "$DIR/work/nextest/project" default default
    nextest_report nextest "$DIR/work/nextest/project" report-skipped report-skipped
}

# gotestsum_report <module folder> <report> <option> ...
gotestsum_report() {
    local folder=$1 report=$2
    shift 2
    (
        cd "$folder"
        # `-p 1` runs one package at a time.
        run "go-$report" "$DIR/raw/go/$report.xml" "$GOBIN/gotestsum" \
            --junitfile "$DIR/raw/go/$report.xml" "$@" -- -count=1 -p 1 ./...
    )
    normalize go "$report" "$DIR/raw/go/$report.xml"
}

# go_junit_report <module folder> <report>: the pipe of its README.
go_junit_report() {
    (
        cd "$1"
        "$GO" test -v -count=1 -p 1 ./... >"$DIR/raw/go/$2.log" 2>&1 || true
        "$GOBIN/go-junit-report" -in "$DIR/raw/go/$2.log" -out "$DIR/raw/go/$2.xml"
    )
    normalize go "$2" "$DIR/raw/go/$2.xml"
}

do_go() {
    go_tools
    fresh go
    local project="$DIR/work/go/project"
    gotestsum_report "$project" default
    gotestsum_report "$project" relative \
        --junitfile-testcase-classname=relative --junitfile-testsuite-name=relative
    gotestsum_report "$project" short \
        --junitfile-testcase-classname=short --junitfile-testsuite-name=short
    go_junit_report "$project" go-junit-report
    gotestsum_report "$project/solo" solo-default
    go_junit_report "$project/solo" solo-go-junit-report
}

do_namesake() {
    nextest_tool
    python_tools
    fresh namesake
    nextest_report namesake "$DIR/work/namesake/project/rust" default nextest
    pytest_report namesake pytest
    npm_tools "$DIR/work/namesake" "$HERE/jest/versions.txt"
    jest_report namesake "$DIR/work/namesake/project/web" jest.config.js jest
}

for runner in $RUNNERS; do
    echo "$runner"
    case "$runner" in
        vitest | jest | pytest | nextest | go | namesake) "do_$runner" ;;
        *) fail "unknown runner: $runner" ;;
    esac
done
