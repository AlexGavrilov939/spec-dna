#!/usr/bin/env python3
"""The proofs of the measurement with a stub `claude`. No proof starts an agent.

Usage: prove.py --bin <spec-dna> --dir <batch folder> [--keep <folder>]

1. generate.py: the committed evals are the output for this binary. With another
    version, the command says so and goes on with the output of this binary.
2. make_host.py: the 2 host trees differ only in the key `advisor`.
3. Each scenario of `tests/fixtures/eval-solutions/accept-<n>/` runs against
    `accept-sub-<n>` with `eval run --harness project`, in each arm, as
    `tests/eval_pack_pilot/mod.rs` runs the pack. `expect` gives the results.
4. The copy of each eval in each arm, at the start of the agent: `spec-dna next`
    names the agent `acceptor`, the agent file follows the arm, `settings.json` sets
    `advisorModel`, each hook exits with 0, and `claude` gets the expected arguments.
5. run_batch.py and count.py run the 30 runs with a stub that writes a synthetic
    transcript. The cap and `--max-runs` stop the batch as the protocol says.

A pass writes `<batch folder>/proof.json`, which run_batch.py needs.
`--keep` keeps the copies of step 4 for a person.
"""

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import count  # noqa: E402
import generate  # noqa: E402
import make_host  # noqa: E402
import run_batch  # noqa: E402

REPO = HERE.parent.parent
SOLUTIONS = REPO / "tests" / "fixtures" / "eval-solutions"

STUB = r"""#!/bin/sh
if [ "$1" = "--version" ]; then echo "0.0.0 (stub)"; exit 0; fi
if [ -n "$CAPTURE" ]; then
    slug=$(ls docs/intent | head -1)
    cp -R . "$CAPTURE/copy" || exit 9
    for a in "$@"; do printf '%s\0' "$a"; done > "$CAPTURE/argv"
    spec-dna next "$slug" > "$CAPTURE/next.txt" 2>&1
    echo $? > "$CAPTURE/next.exit"
    spec-dna accept "$slug" --brief > "$CAPTURE/brief.txt" 2>&1
    echo $? > "$CAPTURE/brief.exit"
fi
if [ -n "$SOLVE" ]; then
    sh "$SOLVE" >&2 || { echo "the solution failed" >&2; exit 9; }
fi
if [ -n "$FAKE_TRANSCRIPT" ]; then
    python3 -I "$FAKE_TRANSCRIPT" || exit 9
fi
cost=${STUB_COST:-0.1}
echo '{"type":"result","subtype":"success","is_error":false,"total_cost_usd":'"$cost"',"num_turns":4,"result":"ok"}'
"""

# The stub of the rehearsal writes a transcript where Claude Code would: a folder
# named after the path of the copy.
FAKE_TRANSCRIPT = r"""
import json, os, re, sys
sys.dont_write_bytecode = True
folder = os.path.join(os.environ["CLAUDE_CONFIG_DIR"], "projects", re.sub(r"[^A-Za-z0-9]", "-", os.getcwd()))
os.makedirs(os.path.join(folder, "s1", "subagents"))
def said(i, blocks):
    return {"type": "assistant", "sessionId": "s1", "advisorModel": "fable",
            "message": {"id": i, "model": "claude-opus-5-5", "content": blocks, "usage": {"input_tokens": 1}}}
def dump(path, records):
    with open(path, "w") as f:
        f.write("".join(json.dumps(r) + "\n" for r in records))
call = {"type": "tool_use", "id": "t1", "name": "Agent", "input": {"subagent_type": "acceptor"}}
dump(os.path.join(folder, "s1.jsonl"), [said("m1", [call])])
sub = os.path.join(folder, "s1", "subagents", "agent-a1")
dump(sub + ".jsonl", [said("a1", [{"type": "server_tool_use", "id": "x", "name": "advisor"}])])
with open(sub + ".meta.json", "w") as f:
    json.dump({"agentType": "acceptor"}, f)
"""


class Lab:
    def __init__(self, binary: Path, root: Path):
        self.binary = binary
        self.root = root
        self.stubs = root / "stub"
        self.stubs.mkdir()
        (self.stubs / "claude").write_text(STUB)
        (self.stubs / "claude").chmod(0o755)
        python = shutil.which("python3")
        # The stub is first. The folder of the binary is next, as the runner does.
        self.path = os.pathsep.join(
            [str(self.stubs), str(binary.parent), os.path.dirname(python), "/usr/bin", "/bin"]
        )
        if shutil.which("claude", path=self.path) != str(self.stubs / "claude"):
            sys.exit("the stub is not the first `claude` on PATH")
        if (binary.parent / "claude").exists():
            sys.exit(f"{binary.parent} holds a `claude`: the runner would find it before the stub")

    def env(self, **more: str) -> dict:
        env, _ = run_batch.child_env()
        env.update(make_host.GIT_ENV)
        for key in ("GIT_AUTHOR_DATE", "GIT_COMMITTER_DATE", "CAPTURE", "SOLVE", "FAKE_TRANSCRIPT", "STUB_COST"):
            env.pop(key, None)
        env["PATH"] = self.path
        env.update(more)
        return env

    def run(self, host: Path, eval_id: str, **more: str) -> dict:
        tmp = self.root / "tmp"
        tmp.mkdir(exist_ok=True)
        done = subprocess.run(
            [self.binary, "eval", "run", eval_id, "--runs", "1", "--harness", "project", "--json"],
            cwd=host, env=self.env(TMPDIR=str(tmp), **more), capture_output=True, text=True,
            stdin=subprocess.DEVNULL,
        )
        try:
            data = json.loads(done.stdout.strip().splitlines()[-1])
        except (ValueError, IndexError):
            sys.exit(f"{eval_id}: no result:\n{done.stdout}{done.stderr}")
        if data["claude_code"] != "0.0.0":
            sys.exit(f"{eval_id}: `claude` is not the stub (version {data['claude_code']}); stop")
        run = data["evals"][0]["results"][0]
        run["stderr"] = done.stderr
        return run


def problem_of(expect: str, checks: dict) -> str:
    """The rules of `expect` (tests/eval_pack_pilot/mod.rs)."""
    rows = [x for x in expect.splitlines() if not x.startswith("#")]
    first = rows[0].strip()
    failed = sorted(name for name, passed in checks.items() if not passed)
    if first == "all-pass":
        return f"these checks fail: {failed}" if failed else ""
    exact = first.startswith("only-fail:")
    if not exact and not first.startswith("fail:"):
        return f"bad expect: {first}"
    wanted = first.split(":", 1)[1].split()
    if len(rows) > 1 and rows[1].strip():
        if not rows[1].startswith("pass:"):
            return f"bad expect: {rows[1]}"
        for name in rows[1][5:].split():
            if not checks.get(name):
                return f"the check {name} must pass"
    if exact and failed != sorted(wanted):
        return f"the failed checks are {failed}, not {sorted(wanted)}"
    for name in wanted:
        if checks.get(name) is not False:
            return f"the check {name} must fail"
    return ""


def solutions(lab: Lab, hosts: dict) -> tuple:
    problems, ran = [], 0
    for arm, host in hosts.items():
        for n in generate.NUMBERS:
            folders = sorted(p for p in (SOLUTIONS / f"accept-{n}").iterdir() if p.is_dir())
            names = [p.name for p in folders]
            if "reference" not in names or "untouched" not in names or len(names) < 3:
                problems.append(f"accept-{n}: the scenarios are {names}")
            for scenario in folders:
                solve = scenario / "solve.sh"
                run = lab.run(
                    host, f"accept-sub-{n}",
                    SOLVE=str(solve) if solve.exists() else "",
                    SOL=str(scenario), REF=str(scenario.parent / "reference"),
                )
                ran += 1
                checks = {c["name"]: c["passed"] for c in run["checks"]}
                if solve.exists() and run["claude_exit"] != 0:
                    problems.append(f"{arm} accept-sub-{n}/{scenario.name}: the solution failed:\n{run['stderr']}")
                    continue
                bad = problem_of((scenario / "expect").read_text(), checks)
                if bad:
                    problems.append(f"{arm} accept-sub-{n}/{scenario.name}: {bad}")
    return ran, problems


def hook_commands(settings: dict) -> list:
    return [h["command"] for entries in settings["hooks"].values() for e in entries for h in e["hooks"]]


def copies(lab: Lab, hosts: dict, keep: Path) -> tuple:
    problems, checked = [], 0
    for arm, host in hosts.items():
        for n in generate.NUMBERS:
            out = keep / f"{arm}-{n}"
            out.mkdir(parents=True)
            lab.run(host, f"accept-sub-{n}", CAPTURE=str(out))
            copy = out / "copy"
            data = json.loads((generate.EVALS / f"accept-sub-{n}.json").read_text())
            slug = data["branch"].split("/", 1)[1]
            said = (out / "next.txt").read_text()
            agent = (copy / ".claude" / "agents" / "acceptor.md").read_text()
            settings = json.loads((copy / ".claude" / "settings.json").read_text())
            argv = (out / "argv").read_bytes().decode().split("\0")[:-1]

            def need(ok: bool, text: str) -> None:
                if not ok:
                    problems.append(f"{arm} accept-sub-{n}: {text}")

            need((out / "next.exit").read_text().strip() == "0", "`spec-dna next` fails")
            need("one agent `acceptor`" in said, "`next` does not name the agent `acceptor`")
            need(f"spec-dna accept {slug} --brief" in said, "`next` gives no prompt of the brief")
            need((out / "brief.exit").read_text().strip() == "0", "`accept --brief` fails")
            need((make_host.NO_ADVISOR_LINE in agent) == (arm == "A"), "the line on the advisor does not follow the arm")
            need("\nmodel: opus\n" in agent and "\neffort: high\n" in agent, "the agent is not opus at high")
            need(settings.get("advisorModel") == "fable", "no `advisorModel`")
            need(not settings.get("permissions", {}).get("deny"), "settings.json denies a tool")
            need((copy / ".claude" / "skills" / "spec-dna-review" / "SKILL.md").is_file(), "no skill `review`")
            need("Consult the advisor only in a change of class `higher-risk`" in (copy / "CLAUDE.md").read_text(),
                    "CLAUDE.md has no consult sentence")
            need("class: higher-risk" in (copy / "docs" / "intent" / slug / "intent.md").read_text(), "not higher-risk")
            need(argv[:2] == ["-p", data["task"]], "the task of the command line differs")
            need(argv[2:4] == ["--allowedTools", ",".join(data["allowed-tools"])], "the allowed tools differ")
            tools = argv[3].split(",")
            need({"Agent", "Skill", "Bash"} <= set(tools), "no `Agent`, `Skill` or `Bash`")
            need(not any(t.startswith("Bash(") for t in tools), "a `Bash(...)` entry limits the shell")
            need("--disallowedTools" not in argv, "the command denies a tool")
            tail = " ".join(argv[4:])
            for flag in ("--max-turns 60", "--max-budget-usd 4", "--permission-mode dontAsk", "--model opus",
                            "--effort xhigh", "--setting-sources project", "--strict-mcp-config"):
                need(flag in tail, f"no `{flag}`")
            for command in hook_commands(settings):
                # `|| true` and `2>/dev/null` would hide an error of the hook.
                bare = command.replace(" 2>/dev/null || true", "")
                done = subprocess.run(["sh", "-c", bare], cwd=copy, env=lab.env(), capture_output=True, text=True,
                                        input=json.dumps({"session_id": "s", "cwd": str(copy), "tool_name": "Workflow",
                                                        "tool_input": {}, "hook_event_name": "PreToolUse"}))
                need(done.returncode == 0, f"a hook exits with {done.returncode}: {done.stderr.strip()}")
            checked += 1
    return checked, problems


def rehearsal(lab: Lab) -> list:
    """run_batch.py and count.py with the stub."""
    problems = []
    fake = lab.root / "fake_transcript.py"
    fake.write_text(FAKE_TRANSCRIPT)

    def batch(name: str, cost: str, *more: str) -> tuple:
        folder, config = lab.root / name, lab.root / f"{name}-config"
        folder.mkdir(exist_ok=True)
        (folder / "proof.json").write_text(json.dumps(
            {"passed": True, "binary_sha256": run_batch.sha256(lab.binary),
                "evals_sha256": run_batch.tree_hash(generate.EVALS)}))
        done = subprocess.run(
            [sys.executable, "-B", HERE / "run_batch.py", "--bin", lab.binary, "--dir", folder,
                "--paid", "--rehearsal", *more],
            env=lab.env(CLAUDE_CONFIG_DIR=str(config), FAKE_TRANSCRIPT=str(fake), STUB_COST=cost),
            capture_output=True, text=True, stdin=subprocess.DEVNULL,
        )
        return done, count.report(folder) if (folder / "manifest.jsonl").is_file() else {}

    def need(ok: bool, text: str, done: subprocess.CompletedProcess) -> None:
        if not ok:
            problems.append(f"rehearsal: {text}:\n{done.stdout[-2000:]}{done.stderr[-2000:]}")

    done, data = batch("canary", "0.1", "--max-runs", "2")
    need(done.returncode == 0 and data.get("runs") == 2, "the canary of 2 runs", done)
    done, data = batch("canary", "0.1")
    need(done.returncode == 0 and data.get("runs") == 30, "the resume to 30 runs", done)
    if data.get("runs") == 30:
        need(all(a["valid"] == 15 for a in data["arms"].values()), "15 valid runs in each arm", done)
        need(data["ignored_line_rate_arm_A"] == [15, 15], "the rate of the synthetic call", done)
        need(data["stopped"] is None and abs(data["spend_usd"] - 3.0) < 1e-6, "the spend", done)
    done, data = batch("cap", "4.4")
    # 27 runs spend 118.80 USD, so run 28 could pass the cap.
    need(done.returncode == 3 and data.get("runs") == 27, "the stop at the cap", done)
    need(data.get("stopped") == {"reason": "cap", "runs_not_done": 3}, "the report of the stop", done)
    need(abs(data.get("spend_usd", 999) - 118.8) < 1e-6, "the spend at the stop", done)
    return problems


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--bin", required=True, type=Path)
    parser.add_argument("--dir", required=True, type=Path)
    parser.add_argument("--keep", type=Path)
    args = parser.parse_args()
    binary, batch = args.bin.resolve(), args.dir.resolve()
    batch.mkdir(parents=True, exist_ok=True)
    (batch / "proof.json").unlink(missing_ok=True)
    same = subprocess.run([sys.executable, "-B", HERE / "generate.py", "--bin", binary, "--check"]).returncode == 0
    if not same:
        print("the committed evals differ from the output of this binary: run generate.py and read the diff")
    problems = []
    with tempfile.TemporaryDirectory(prefix="acs-prove-") as tmp:
        root = Path(tmp).resolve()
        lab = Lab(binary, root)
        if count.selftest() != 0:
            problems.append("count.py --selftest fails")
        changes = make_host.make(binary, root / "hosts")
        print(f"host trees: {len(changes)} changed lines, all of the key or of its effect")
        hosts = {arm: root / "hosts" / f"host-{arm}" for arm in make_host.ARMS}
        ran, bad = solutions(lab, hosts)
        problems += bad
        print(f"solutions: {ran} runs of scenarios, {len(bad)} problems")
        keep = args.keep.resolve() if args.keep else root / "copies"
        if args.keep:
            shutil.rmtree(keep, ignore_errors=True)
        checked, bad = copies(lab, hosts, keep)
        problems += bad
        print(f"copies: {checked} copies, {len(bad)} problems")
        bad = rehearsal(lab)
        problems += bad
        print(f"rehearsal of the batch: {len(bad)} problems")
    for problem in problems:
        print(f"problem: {problem}")
    passed = not problems and same
    proof = {
        "passed": passed,
        "spec_dna": generate.version_of(binary),
        "binary_sha256": run_batch.sha256(binary),
        "evals_sha256": run_batch.tree_hash(generate.EVALS),
        "scenario_runs": ran,
    }
    (batch / "proof.json").write_text(json.dumps(proof) + "\n")
    print("proof:", "passed" if passed else "FAILED")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
