#!/usr/bin/env python3
"""Runs the batch of the measurement, one `eval run --harness project` for each run.

Usage: run_batch.py --bin <spec-dna> --dir <batch folder>              (dry run)
        run_batch.py --bin <spec-dna> --dir <batch folder> --paid [--max-runs <n>]

With no `--paid`, the command starts no agent. It makes the host trees, runs
`eval run --dry-run` in each one and prints the order of the runs.

With `--paid`, the command spends money. It needs `proof.json` of prove.py for the
same binary and the same evals. One command of the runner is one run, for 3 reasons:
a plain `eval run` writes its result only at its end and has no `--resume`, the 2
arms can take turns, and each run gets its own TMPDIR. The name of that folder is in
the path of the copy, so it names the folder of the transcript under
`<config dir>/projects/`. After each run, the command copies the transcript files into
`transcripts/<name>/`. The same command resumes: it skips each run that is done.

Do not stop the command with Ctrl-C. A plain `eval run` catches no signal, and its
agent has its own process group, so the agent goes on and spends up to the budget of
the run. README.md, "Stops", gives the rules.

Exit codes: 0 each run is done, or `--max-runs` is reached; 3 a stop (the manifest
and the output give the reason).
"""

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.dont_write_bytecode = True

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import count  # noqa: E402
import generate  # noqa: E402
import make_host  # noqa: E402

CAP_USD = 120.0
BUDGET_USD = float(generate.MAX_BUDGET_USD)
VERSION = "0.8.1"
MAX_INVALID = 5
EPS = 1e-9
# A variable of the shell that starts the batch can change the team of a run.
DROPPED = (
    "ANTHROPIC_MODEL",
    "CLAUDE_CODE_DISABLE_ADVISOR_TOOL",
    "CLAUDE_CODE_EFFORT_LEVEL",
    "CLAUDE_CODE_PLUGIN_DIRS",
    "CLAUDE_CODE_SUBAGENT_MODEL",
    "MAX_THINKING_TOKENS",
    "SPEC_DNA_EVAL_CHECK_TIMEOUT",
    "SPEC_DNA_EVAL_TIMEOUT",
)


def slots() -> list:
    """The 30 runs. The arms take turns, and the first arm of a pair changes."""
    out = []
    for n in range(1, generate.RUNS + 1):
        for i in generate.NUMBERS:
            for arm in ("A", "B") if (i + n) % 2 == 0 else ("B", "A"):
                out.append((arm, f"accept-sub-{i}", n))
    return out


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def tree_hash(root: Path) -> str:
    digest = hashlib.sha256()
    for path in sorted(root.rglob("*")):
        rel = path.relative_to(root)
        if path.is_file() and ".git" not in rel.parts and rel.parts[:2] != ("evals", "results"):
            digest.update(f"{rel}\0".encode() + path.read_bytes() + b"\0")
    return digest.hexdigest()


def append(batch: Path, event: dict) -> None:
    with open(batch / "manifest.jsonl", "a", encoding="utf-8") as f:
        f.write(json.dumps({"epoch": int(time.time()), **event}) + "\n")
        f.flush()
        os.fsync(f.fileno())


def child_env() -> tuple:
    env = dict(os.environ)
    dropped = sorted(k for k in DROPPED if env.pop(k, None) is not None)
    return env, dropped


def projects_dir(given: Path) -> Path:
    if given:
        return given
    base = os.environ.get("CLAUDE_CONFIG_DIR")
    return Path(base) / "projects" if base else Path.home() / ".claude" / "projects"


def keep_transcript(projects: Path, key: str, target: Path) -> int:
    """Copies the transcript files of the copies below the TMPDIR `key`."""
    # Claude Code names a project folder after its path, with `-` for each other character.
    mark = "-" + re.sub(r"[^A-Za-z0-9]", "-", key) + "-spec-dna-eval-"
    copied = 0
    if not projects.is_dir():
        return 0
    for folder in sorted(projects.iterdir()):
        if mark not in folder.name or not folder.is_dir():
            continue
        for path in sorted(folder.rglob("*")):
            if path.is_file() and (path.name.endswith(".jsonl") or path.name.endswith(".meta.json")):
                to = target / path.relative_to(folder)
                to.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(path, to)
                copied += 1
    return copied


def one_run(binary: Path, host: Path, eval_id: str, env: dict) -> tuple:
    done = subprocess.run(
        [binary, "eval", "run", eval_id, "--runs", "1", "--harness", "project",
            "--max-total-usd", str(generate.MAX_BUDGET_USD), "--out", "evals/results", "--json"],
        cwd=host, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, text=True,
    )
    try:
        data = json.loads(done.stdout.strip().splitlines()[-1])
    except (ValueError, IndexError):
        data = None
    return done.returncode, data


def status_of(run: dict) -> str:
    """`run`, or `session-error`: `claude` failed for a reason that is no limit of the run."""
    subtype = str(run.get("subtype") or "")
    if run["claude_exit"] == 0 or subtype == "timeout" or subtype.startswith("error_max_"):
        return "run"
    return "session-error"


def prepare(binary: Path, batch: Path) -> dict:
    """The host trees of the batch. A batch keeps the trees of its start."""
    hosts = {arm: batch / f"host-{arm}" for arm in make_host.ARMS}
    if not any(h.exists() for h in hosts.values()):
        make_host.make(binary, batch)
    else:
        make_host.prove_pair(hosts["A"], hosts["B"])
    return hosts


def check_proof(binary: Path, batch: Path) -> None:
    path = batch / "proof.json"
    if not path.is_file():
        sys.exit(f"{path} is absent: run prove.py --bin <the same binary> --dir <this batch folder> first")
    proof = json.loads(path.read_text())
    if not proof.get("passed") or proof.get("binary_sha256") != sha256(binary):
        sys.exit("proof.json is not a passed proof of this binary: run prove.py again")
    if proof.get("evals_sha256") != tree_hash(generate.EVALS):
        sys.exit("the evals changed after the proof: run prove.py again")


def dry_run(binary: Path, hosts: dict) -> int:
    env, _ = child_env()
    total = 0.0
    for arm, host in hosts.items():
        done = subprocess.run(
            [binary, "eval", "run", "--harness", "project", "--runs", str(generate.RUNS),
                "--max-total-usd", "60", "--dry-run"],
            cwd=host, env=env, capture_output=True, text=True, stdin=subprocess.DEVNULL,
        )
        print(f"arm {arm}:\n{done.stdout}{done.stderr}", end="")
        if done.returncode != 0:
            return done.returncode
        found = re.search(r"estimate ([0-9.]+) USD", done.stdout)
        total += float(found.group(1))
    order = slots()
    print(f"both arms: {len(order)} runs, estimate {total:.2f} USD, cap {CAP_USD:.2f} USD")
    print("order: " + " ".join(f"{a}{e[-1]}.{n}" for a, e, n in order))
    return 0


def paid(args: argparse.Namespace, binary: Path, batch: Path, hosts: dict) -> int:
    version = generate.version_of(binary)
    if version != VERSION and not args.rehearsal:
        sys.exit(f"the batch needs spec-dna {VERSION}; this binary is {version}")
    check_proof(binary, batch)
    if subprocess.run([sys.executable, "-B", HERE / "generate.py", "--bin", binary, "--check"]).returncode != 0:
        if not args.rehearsal:
            sys.exit("the committed evals are not the output of generate.py for this binary")
    if subprocess.run(["python3", "-c", "import tomllib"]).returncode != 0:
        sys.exit("`python3` on PATH has no module tomllib, and the checks need it")
    env, dropped = child_env()
    order = slots()
    head = {
        "event": "batch",
        "spec_dna": version,
        "binary_sha256": sha256(binary),
        "evals_sha256": tree_hash(generate.EVALS),
        "hosts_sha256": {arm: tree_hash(host) for arm, host in hosts.items()},
        "planned_runs": len(order),
        "cap_usd": CAP_USD,
        "dropped_variables": dropped,
    }
    events = count.read_manifest(batch) if (batch / "manifest.jsonl").is_file() else []
    old = next((e for e in events if e.get("event") == "batch"), None)
    if old is None:
        append(batch, head)
    else:
        for key in ("spec_dna", "binary_sha256", "evals_sha256", "hosts_sha256"):
            if old[key] != head[key]:
                sys.exit(f"the batch started with another value of `{key}`; do not mix 2 setups")
        append(batch, {"event": "resume", "dropped_variables": dropped})
    projects = projects_dir(args.projects)
    done_now = 0
    for arm, eval_id, n in order:
        events = count.read_manifest(batch)
        ends = [e for e in events if e.get("event") == "end"]
        if any(e["status"] == "run" and (e["arm"], e["eval"], e["run"]) == (arm, eval_id, n) for e in ends):
            continue
        if args.max_runs is not None and done_now >= args.max_runs:
            print(f"--max-runs {args.max_runs} is reached; run the command again to resume")
            return 0
        report = count.report(batch)
        left = len(order) - report["runs"]

        def stop(reason: str) -> int:
            not_done = len(order) - count.report(batch)["runs"]
            append(batch, {"event": "stop", "reason": reason, "runs_not_done": not_done})
            print(f"stopped: {reason}; {not_done} of {len(order)} runs are not done; "
                    f"spend {count.report(batch)['spend_usd']:.2f} USD of {CAP_USD:.2f} USD")
            return 3

        if report["spend_usd"] + BUDGET_USD > CAP_USD + EPS:
            return stop("cap")
        if sum(1 for r in report["each_run"] if not r["valid"]) >= MAX_INVALID:
            return stop("invalid-runs")
        versions = report["claude_code"]
        if len(versions) > 1:
            return stop("claude-version-changed")
        attempt = 1 + sum(1 for e in events if e.get("event") == "start" and e["name"].startswith(f"{arm}-{eval_id[-1]}-{n}-"))
        name = f"{arm}-{eval_id[-1]}-{n}-{attempt}"
        # The time makes the key new in each batch, so an old folder never matches.
        key = f"acs-{int(time.time())}-{name}"
        tmp = Path(tempfile.gettempdir()) / key
        tmp.mkdir(mode=0o700)
        append(batch, {"event": "start", "name": name, "key": key, "budget_usd": BUDGET_USD})
        print(f"[{report['runs'] + 1} of {len(order)}, {left} left, spend {report['spend_usd']:.2f} USD] "
                f"arm {arm} {eval_id} run {n} attempt {attempt}", flush=True)
        code, data = one_run(binary, hosts[arm], eval_id, {**env, "TMPDIR": str(tmp)})
        shutil.rmtree(tmp, ignore_errors=True)
        if data is None:
            # The attempt has no end, so the spend counts its budget.
            return stop(f"runner-error-{code}")
        results = data["evals"][0]["results"]
        end = {"event": "end", "name": name, "arm": arm, "eval": eval_id, "run": n,
                "claude_code": data.get("claude_code"), "spend_usd": data["spend_usd"]}
        if not results:
            append(batch, {**end, "status": "not-started"})
            return stop(str(data.get("stopped")))
        files = keep_transcript(projects, key, batch / "transcripts" / name)
        status = status_of(results[0])
        append(batch, {**end, "status": status, "result": results[0], "transcript_files": files})
        done_now += 1
        if status != "run":
            return stop("session-error")
        if files == 0:
            return stop("no-transcript")
    append(batch, {"event": "complete"})
    print(f"each run is done; spend {count.report(batch)['spend_usd']:.2f} USD")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--bin", required=True, type=Path)
    parser.add_argument("--dir", required=True, type=Path)
    parser.add_argument("--paid", action="store_true")
    parser.add_argument("--max-runs", type=int)
    parser.add_argument("--projects", type=Path, help="the folder `projects` of the config folder of Claude Code")
    parser.add_argument("--rehearsal", action="store_true", help="allows another version; prove.py uses it with a stub")
    args = parser.parse_args()
    binary, batch = args.bin.resolve(), args.dir.resolve()
    if args.rehearsal:
        stub = shutil.which("claude")
        said = subprocess.run([stub, "--version"], capture_output=True, text=True).stdout if stub else ""
        if not said.startswith("0.0.0 "):
            sys.exit("--rehearsal needs the stub `claude` of prove.py first on PATH")
    batch.mkdir(parents=True, exist_ok=True)
    hosts = prepare(binary, batch)
    if not args.paid:
        return dry_run(binary, hosts)
    return paid(args, binary, batch, hosts)


if __name__ == "__main__":
    sys.exit(main())
