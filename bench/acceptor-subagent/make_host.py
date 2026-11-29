#!/usr/bin/env python3
"""Makes the 2 host trees of the measurement: `host-A` and `host-B`.

Usage: make_host.py --bin <spec-dna> --out <folder that has no host tree>

A host tree is the project that runs `eval run --harness project`. The runner copies
`CLAUDE.md`, `AGENTS.md`, `REVIEW.md` and `.claude/` of it into the copy of each run.
`spec-dna init --non-interactive` of the binary writes these files from the table
`[harness]`. The 2 trees differ in one key only: `advisor` of the entry `acceptor`
(arm A `false`, arm B `true`). The command proves this, and it exits with code 1 if
another line differs.
"""

import argparse
import difflib
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

sys.dont_write_bytecode = True

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import generate  # noqa: E402

ARMS = {"A": "false", "B": "true"}
NO_ADVISOR_LINE = "Advisor: do not consult the advisor in this task."
GIT_ENV = {
    "GIT_AUTHOR_NAME": "bench",
    "GIT_AUTHOR_EMAIL": "bench@example.invalid",
    "GIT_COMMITTER_NAME": "bench",
    "GIT_COMMITTER_EMAIL": "bench@example.invalid",
    "GIT_AUTHOR_DATE": "2000-01-01T00:00:00Z",
    "GIT_COMMITTER_DATE": "2000-01-01T00:00:00Z",
    "GIT_CONFIG_GLOBAL": "/dev/null",
    "GIT_CONFIG_NOSYSTEM": "1",
}


def config(version: str, advisor: str) -> str:
    table = generate.FIXTURE_HARNESS.replace(
        'acceptor = { claude-code = "opus", effort = "high" }',
        f'acceptor = {{ claude-code = "opus", effort = "high", advisor = {advisor} }}',
    )
    assert f"advisor = {advisor}" in table
    # `max-total-usd` is the cap of one command. run_batch.py gives one run to one command.
    return (
        f'spec-dna = "{version}"\nprofile = "standard"\n\n'
        '[change]\npolicy = "three-class"\ngate = "block"\nbase = "main"\napproval = "base"\n\n'
        '[[roots]]\npath = "docs"\ntype = "mixed"\ndefault-type = "requirements"\nstatus = "active"\n\n'
        f'[evals]\ndir = "evals"\nruns = {generate.RUNS}\nmax-total-usd = {generate.MAX_BUDGET_USD}\n'
        + table
    )


def command(args: list, cwd: Path, env: dict) -> str:
    done = subprocess.run(args, cwd=cwd, env=env, capture_output=True, text=True, stdin=subprocess.DEVNULL)
    if done.returncode != 0:
        sys.exit(f"{' '.join(map(str, args[:3]))} failed:\n{done.stdout}{done.stderr}")
    return done.stdout


def make_one(binary: Path, root: Path, advisor: str) -> None:
    env = {**os.environ, **GIT_ENV, "PATH": f"{binary.parent}{os.pathsep}{os.environ['PATH']}"}
    root.mkdir(parents=True)
    command(["git", "init", "-q", "-b", "main"], root, env)
    (root / "spec-dna.toml").write_text(config(generate.version_of(binary), advisor))
    (root / "docs").mkdir()
    (root / "docs" / ".gitkeep").write_text("")
    # The host file replaces the file of the fixture in the copy, so it keeps its text.
    fixture_agents = (generate.EVALS / "fixtures" / "accept-sub-1" / "AGENTS.md").read_text()
    (root / "AGENTS.md").write_text(fixture_agents)
    shutil.copytree(generate.EVALS, root / "evals")
    command([binary, "init", "--non-interactive"], root, env)
    (root / ".gitignore").write_text("evals/results/\n")
    command(["git", "add", "-A"], root, env)
    command(["git", "-c", "commit.gpgsign=false", "commit", "-q", "--no-verify", "-m", "host"], root, env)


def listed(root: Path) -> dict:
    """The files of a tree. The results of the runs are no part of the setup."""
    out = {}
    for path in sorted(root.rglob("*")):
        parts = path.relative_to(root).parts
        if path.is_file() and ".git" not in parts and parts[:2] != ("evals", "results"):
            out[str(path.relative_to(root))] = path.read_text()
    return out


def prove_pair(a: Path, b: Path) -> list:
    """The differences of the 2 trees. Exits if a difference is not the key or its effect."""
    left, right = listed(a), listed(b)
    if left.keys() != right.keys():
        sys.exit(f"the 2 trees do not have the same files: {sorted(left.keys() ^ right.keys())}")
    differ = sorted(k for k in left if left[k] != right[k])
    if differ != [".claude/agents/acceptor.md", "spec-dna.toml"]:
        sys.exit(f"the 2 trees differ in other files: {differ}")
    changes = []
    for path in differ:
        lines = [
            line
            for line in difflib.unified_diff(left[path].splitlines(), right[path].splitlines(), lineterm="", n=0)
            if line[:1] in "+-" and not line.startswith(("+++", "---"))
        ]
        changes += [f"{path}: {line}" for line in lines]
        if path == "spec-dna.toml":
            if len(lines) != 2 or lines[0][1:].replace("advisor = false", "advisor = true") != lines[1][1:]:
                sys.exit(f"spec-dna.toml differs in more than the key: {lines}")
        else:
            other = [x for x in lines if not (NO_ADVISOR_LINE in x or x[1:].strip() == "" or "<!-- spec-dna" in x)]
            if other:
                sys.exit(f"{path} differs in more than the line on the advisor: {other}")
    if NO_ADVISOR_LINE not in left[".claude/agents/acceptor.md"]:
        sys.exit("arm A has no line on the advisor in acceptor.md")
    if NO_ADVISOR_LINE in right[".claude/agents/acceptor.md"]:
        sys.exit("arm B has the line on the advisor in acceptor.md")
    settings = json.loads(left[".claude/settings.json"])
    if settings.get("advisorModel") != "fable":
        sys.exit("settings.json does not set `advisorModel` to `fable`")
    return changes


def make(binary: Path, out: Path) -> list:
    roots = {arm: out / f"host-{arm}" for arm in ARMS}
    for root in roots.values():
        if root.exists():
            sys.exit(f"{root} exists; give a folder with no host tree")
    for arm, advisor in ARMS.items():
        make_one(binary, roots[arm], advisor)
    return prove_pair(roots["A"], roots["B"])


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--bin", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    for line in make(args.bin.resolve(), args.out.resolve()):
        print(line)
    print(f"host-A and host-B are in {args.out.resolve()}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
