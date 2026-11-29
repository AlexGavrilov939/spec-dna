#!/usr/bin/env python3
"""Writes the evals `accept-sub-1` to `accept-sub-5` from the output of `spec-dna eval pack`.

Usage: generate.py --bin <spec-dna> [--check]

The command runs `eval pack` of the binary in a temporary project. It copies the
fixtures, the changes and the checks of `accept-1` to `accept-5`, so no person
copies a fixture by hand. It changes these items only (README.md, "The evals"):

- the id and the paths of `fixture` and `change`;
- the task, `max-turns` and `max-budget-usd`;
- the allowed tools: `Bash` in place of each entry `Bash(...)`, and `Skill` and `Agent`;
- the key `skill`, which it removes, because a plain `eval run` does not read it;
- `spec-dna.toml` of each fixture, which gets the table `[harness]` of FIXTURE_HARNESS.

With `--check`, the command writes nothing. It compares its output with the
committed folder `evals/` and prints each path that differs. Exit code 1 means a
difference.
"""

import argparse
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True

HERE = Path(__file__).resolve().parent
EVALS = HERE / "evals"
NUMBERS = (1, 2, 3, 4, 5)
RUNS = 3
MAX_TURNS = 60
MAX_BUDGET_USD = 4

# `spec-dna next` names the agent `acceptor` only if `spec-dna.toml` of the copy has
# that role on. The runner takes this file from the fixture, not from the host. The
# table is the same in both arms, and it has no key `advisor`: only the host trees
# have that key (make_host.py).
FIXTURE_HARNESS = """
[harness]
level = "lean"
skills = ["review"]
review-md = false
protect-tests = "off"

[harness.roles]
advisor = { claude-code = "fable", agent = "opus", effort = "xhigh" }
acceptor = { claude-code = "opus", effort = "high" }
"""

# The tools of the pack that are no `Bash(<prefix>:*)` entry, in the order of the pack.
PACK_TOOLS = ("Read", "Grep", "Glob", "Write", "Edit")

CHECK_SH = """# `eval run` needs this file and sources it before each check. The checks of
# these evals call no function of it.
"""


def task(slug: str) -> str:
    return f"Run `spec-dna next {slug}` and do its item `review` exactly."


def run(args: list, cwd: Path) -> str:
    done = subprocess.run(args, cwd=cwd, capture_output=True, text=True)
    if done.returncode != 0:
        sys.exit(f"{' '.join(map(str, args[:3]))} failed:\n{done.stdout}{done.stderr}")
    return done.stdout


def version_of(binary: Path) -> str:
    return run([binary, "--version"], HERE).split()[1]


def pack(binary: Path, root: Path) -> Path:
    """A temporary project with the pack of the binary. Returns `evals/pack`."""
    run(["git", "init", "-q", "-b", "main"], root)
    (root / "spec-dna.toml").write_text(
        f'spec-dna = "{version_of(binary)}"\n\n[evals]\nmax-total-usd = 50\n\n[[roots]]\npath = "docs"\n'
    )
    (root / "docs").mkdir()
    (root / "docs" / "a.md").write_text("# A\n\nText.\n")
    run([binary, "eval", "pack"], root)
    return root / "evals" / "pack"


def slug_of(source: dict) -> str:
    prefix = "feature/"
    branch = source["branch"]
    if not branch.startswith(prefix):
        sys.exit(f"{source['id']}: the branch is not `{prefix}<slug>`")
    return branch[len(prefix) :]


def eval_of(source: dict, n: int) -> dict:
    name = f"accept-sub-{n}"
    tools = list(source["allowed-tools"])
    if "Agent" in tools or "Skill" in tools or "Bash" in tools:
        sys.exit(f"{source['id']}: the pack now has `Agent`, `Skill` or `Bash`; read the protocol again")
    # Protocol 2: each entry `Bash(<prefix>:*)` of the pack gives way to `Bash`, so the
    # acceptor can run its usual shell commands (README.md, "Protocol 2"). The other
    # entries of the pack stay as they are, and the command stops if they are not these.
    rest = [t for t in tools if not t.startswith("Bash(")]
    if rest != list(PACK_TOOLS) or len(rest) == len(tools):
        sys.exit(f"{source['id']}: the tools of the pack are not the ones of the protocol: {tools}")
    # `Skill` lets the session read the skill `review`. `Agent` lets it start the acceptor.
    tools = rest + ["Bash", "Skill", "Agent"]
    return {
        "id": name,
        "task": task(slug_of(source)),
        "fixture": f"evals/fixtures/{name}",
        "branch": source["branch"],
        "change": f"evals/changes/{name}",
        "allowed-tools": tools,
        "max-turns": MAX_TURNS,
        "max-budget-usd": MAX_BUDGET_USD,
        "runs": RUNS,
        "checks": source["checks"],
    }


def build(binary: Path, out: Path) -> None:
    with tempfile.TemporaryDirectory() as tmp:
        source = pack(binary, Path(tmp))
        out.mkdir(parents=True)
        (out / "check.sh").write_text(CHECK_SH)
        for n in NUMBERS:
            old, new = f"accept-{n}", f"accept-sub-{n}"
            data = json.loads((source / f"{old}.json").read_text())
            (out / f"{new}.json").write_text(json.dumps(eval_of(data, n), indent=2) + "\n")
            shutil.copytree(source / "fixtures" / old, out / "fixtures" / new)
            shutil.copytree(source / "changes" / old, out / "changes" / new)
            toml = out / "fixtures" / new / "spec-dna.toml"
            text = toml.read_text()
            if "[harness" in text:
                sys.exit(f"{old}: the fixture now has a table [harness]; read the protocol again")
            toml.write_text(text + FIXTURE_HARNESS)
        prove_equal(source, out)


def files_of(root: Path) -> dict:
    return {str(p.relative_to(root)): p.read_bytes() for p in sorted(root.rglob("*")) if p.is_file()}


def prove_equal(source: Path, out: Path) -> None:
    """Each check and each file of a fixture is the one of the pack."""
    for n in NUMBERS:
        old, new = f"accept-{n}", f"accept-sub-{n}"
        a = json.loads((source / f"{old}.json").read_text())
        b = json.loads((out / f"{new}.json").read_text())
        assert a["checks"] == b["checks"], f"{new}: the checks differ"
        assert a["branch"] == b["branch"], f"{new}: the branch differs"
        assert files_of(source / "changes" / old) == files_of(out / "changes" / new), f"{new}: the change differs"
        want = files_of(source / "fixtures" / old)
        got = files_of(out / "fixtures" / new)
        want["spec-dna.toml"] += FIXTURE_HARNESS.encode()
        assert want == got, f"{new}: the fixture differs"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--bin", required=True, type=Path)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    binary = args.bin.resolve()
    with tempfile.TemporaryDirectory() as tmp:
        fresh = Path(tmp) / "evals"
        build(binary, fresh)
        want = files_of(fresh)
        if args.check:
            have = files_of(EVALS) if EVALS.is_dir() else {}
            differ = sorted(k for k in want.keys() | have.keys() if want.get(k) != have.get(k))
            for path in differ:
                print(f"differs: evals/{path}")
            print(f"check: {len(want)} files from spec-dna {version_of(binary)}, {len(differ)} differ")
            return 1 if differ else 0
        if EVALS.exists():
            shutil.rmtree(EVALS)
        shutil.copytree(fresh, EVALS)
    print(f"wrote {len(want)} files from spec-dna {version_of(binary)} to {EVALS}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
