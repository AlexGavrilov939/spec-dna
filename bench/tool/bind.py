#!/usr/bin/env python3
"""Benchmark of the bind of many tags above tests with one title.

The target (design 0.8.1, part B, sections 2 and 8.9): 2,000 tags above tests
with one title, and 600,000 cases of that title in other files. `check
--reports --all` takes at most 1 s more than baseline A: the same project, with
the 2,000 test files and no `covers:` line. The 3 loads:

    L8   Vitest: the `classname` is the path of one of 1,000 other files
    L9   the defaults of jest-junit: the `classname` equals the name
    L10  the line format, with the path `-`

Each tag is in a test file of its own, and its own case is in the report.
Baseline A has the same report. All names are made up.

For each load, the harness runs baseline A, the tags and B once each as a
warm-up, then in paired rounds: baseline A and the tags, one run after the
other, in an order that changes from round to round. Each run records the wall
time, the CPU time (user and system) and the peak RSS from wait4, and the load
average of the machine before and after it. The target holds when:

1.  The median over the rounds of the difference of the CPU time, the tags less
    baseline A, is at most 1 s: the load of other processes does not add to the
    CPU time of a process.
2.  Each round whose load average stays below 2 holds the same limit in wall
    time.
3.  The median peak RSS with the tags is at most 1.25 times the one of
    baseline A.

Each round also runs B once, outside the pair: the project with no tagged test
file, and a report without the cases of the tags. Baseline A less B is the cost
of the test files alone. The target does not read it.

The harness also runs the binary once with a smaller number of tags, and the
base binary once on B and once with the tags, with a limit of time, as the
comparison. The target does not read these runs of the base.

    python3 bench/tool/bind.py --base PATH --out bench/results/tool-bind.json

It runs only on Unix (os.wait4). CI does not run it: a shared runner has no
stable time.
"""
import argparse
import json
import os
import platform
import re
import shutil
import statistics
import subprocess
import sys
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
BIN = os.path.join(ROOT, "target", "release", "spec-dna")
GIT = ["git", "-c", "commit.gpgsign=false", "-c", "user.name=bench", "-c", "user.email=bench@example.org"]
LOADS = {"L8": "vitest", "L9": "jest", "L10": "lines"}
OTHER_FILES = 1000
LIMIT_SECONDS = 1.0
RSS_RATIO = 1.25
QUIET_LOAD = 2.0


def sh(*cmd, cwd=None):
    return subprocess.run(cmd, capture_output=True, text=True, check=True, cwd=cwd).stdout.strip()


def write(root, path, text):
    full = os.path.join(root, path)
    os.makedirs(os.path.dirname(full), exist_ok=True)
    with open(full, "w", encoding="utf-8") as f:
        f.write(text)


def report_case(shape, name, path):
    if shape == "vitest":
        return '<testcase classname="{}" name="{}"/>\n'.format(path, name.replace(">", "&gt;"))
    if shape == "jest":
        return '<testcase classname="{0}" name="{0}"/>\n'.format(name)
    return "pass\t-\t{}\n".format(name)


def project(root, version, shape, cases, tags, covers=True):
    """Writes the project of one load and makes it a git repository. With no
    `covers`, the test files of the tags have a comment in place of the tag."""
    shutil.rmtree(root, ignore_errors=True)
    os.makedirs(root)
    write(
        root,
        "spec-dna.toml",
        'spec-dna = "{}"\nprofile = "standard"\n\n[evidence]\nreports = ["reports/*"]\n\n'
        '[[roots]]\npath = "docs"\ntype = "mixed"\n\n[layers.requirements]\ntypes = ["requirements"]\n'.format(version),
    )
    write(
        root,
        "docs/requirements/views.md",
        "---\nstatus: active\n---\n# Views\n\n## Requirements\n\n- **draw**: The view SHALL draw.\n",
    )
    write(root, ".gitignore", "reports/\n")
    for j in range(tags):
        write(
            root,
            "tests/t{}.test.ts".format(j),
            "describe('T{}', () => {{\n  // {}\n  it('renders', () => {{\n  }});\n}});\n".format(
                j, "covers: requirements/views#draw" if covers else "a test"
            ),
        )
    for k in range(OTHER_FILES):
        write(root, "tests/w{}.test.ts".format(k), "describe('W', () => {\n  it('renders', () => {\n  });\n});\n")
    sep = " > " if shape == "vitest" else " "
    rows = [
        report_case(shape, "W{}{}renders".format(i, sep), "tests/w{}.test.ts".format(i % OTHER_FILES))
        for i in range(cases)
    ]
    rows += [report_case(shape, "T{}{}renders".format(j, sep), "tests/t{}.test.ts".format(j)) for j in range(tags)]
    if shape == "lines":
        write(root, "reports/r.txt", "spec-dna-report 1\n" + "".join(rows))
    else:
        head = '<?xml version="1.0"?>\n<testsuite name="load" tests="{}">\n'.format(len(rows))
        write(root, "reports/r.xml", head + "".join(rows) + "</testsuite>\n")
    sh(*GIT, "init", "-q", "-b", "main", cwd=root)
    sh(*GIT, "add", "-A", cwd=root)
    sh(*GIT, "commit", "-q", "-m", "load", cwd=root)
    return root


def once(binary, repo, limit=None):
    """One run of `check --reports --all`, with its time, memory and load."""
    out_path = os.path.join(repo, ".git", "bench-out.txt")
    load_before = os.getloadavg()[0]
    with open(out_path, "wb") as out:
        start = time.perf_counter()
        process = subprocess.Popen([binary, "check", "--reports", "--all"], cwd=repo, stdout=out, stderr=out)
        killed = []

        def stop():
            killed.append(True)
            process.kill()

        timer = threading.Timer(limit, stop) if limit else None
        if timer:
            timer.start()
        _, status, usage = os.wait4(process.pid, 0)
        wall = time.perf_counter() - start
        if timer:
            timer.cancel()
    process.returncode = os.waitstatus_to_exitcode(status)
    rss = usage.ru_maxrss if sys.platform == "darwin" else usage.ru_maxrss * 1024
    with open(out_path, encoding="utf-8", errors="replace") as f:
        lines = f.read().splitlines()
    if not killed and process.returncode not in (0, 1):
        raise RuntimeError("check exited {}: {}".format(process.returncode, "\n".join(lines[-5:])))
    # A report that is missing, stale or unreadable is not read, so the run
    # binds nothing and its time is no measure.
    for line in lines:
        if any(" {} ".format(code) in line for code in ("SD613", "SD614", "SD615")):
            raise RuntimeError("a report problem: {}".format(line[:300]))
    summary = [line for line in lines if line.startswith("spec-dna check:")]
    counts = re.search(r"(\d+) errors? and (\d+) warnings?", summary[-1]) if summary else None
    unproven = [line for line in lines if " SD616 requirement-unproven: " in line]
    if unproven:
        raise RuntimeError("a tag is not proven: {}".format(unproven[0][:300]))
    return {
        "wall_s": round(wall, 3),
        "cpu_s": round(usage.ru_utime + usage.ru_stime, 3),
        "peak_rss_mb": round(rss / 1e6, 1),
        "load_before": round(load_before, 2),
        "load_after": round(os.getloadavg()[0], 2),
        "timed_out": bool(killed),
        "errors": int(counts.group(1)) if counts else None,
        "warnings": int(counts.group(2)) if counts else None,
        "summary": summary[-1] if summary else None,
    }


def measure(a, name, shape, version):
    folder = os.path.join(a.work, name)
    counts = sorted({0, a.some, a.tags})
    repos = {n: project(os.path.join(folder, str(n)), version, shape, a.cases, n) for n in counts}
    baseline = project(os.path.join(folder, "a"), version, shape, a.cases, a.tags, covers=False)
    pair = {"a": baseline, "tags": repos[a.tags]}
    for repo in list(repos.values()) + [baseline]:
        sh(a.bin, "evidence", "stamp", cwd=repo)
    for repo in (baseline, repos[a.tags], repos[0]):
        once(a.bin, repo)  # warm-up
    rounds = []
    for i in range(a.rounds):
        order = ["a", "tags"] if i % 2 == 0 else ["tags", "a"]
        runs = {key: once(a.bin, pair[key]) for key in order}
        without, with_tags = runs["a"], runs["tags"]
        loads = [r[key] for r in (without, with_tags) for key in ("load_before", "load_after")]
        rounds.append(
            {
                "first": order[0],
                "a": without,
                "tags": with_tags,
                "cpu_difference_s": round(with_tags["cpu_s"] - without["cpu_s"], 3),
                "wall_difference_s": round(with_tags["wall_s"] - without["wall_s"], 3),
                "load_below_2": max(loads) < QUIET_LOAD,
                "b": once(a.bin, repos[0]),
            }
        )
        print(
            "  {} round {}: cpu {:+.3f} s, wall {:+.3f} s, load {}".format(
                name, i + 1, rounds[-1]["cpu_difference_s"], rounds[-1]["wall_difference_s"], loads
            ),
            flush=True,
        )
    fewer = once(a.bin, repos[a.some])
    base = base_b = None
    if a.base:
        for n in (0, a.tags):
            sh(a.base, "evidence", "stamp", cwd=repos[n])
        # On B, the base against the branch: the limits compare the branch with
        # itself, so they do not show a slower read of the reports.
        base_b = once(a.base, repos[0], limit=a.limit)
        base = once(a.base, repos[a.tags], limit=a.limit)
    shutil.rmtree(folder, ignore_errors=True)
    median = lambda values: round(statistics.median(values), 3)
    of = lambda run, key: median([r[run][key] for r in rounds])
    cpu = median([r["cpu_difference_s"] for r in rounds])
    rss_a = of("a", "peak_rss_mb")
    rss_tags = of("tags", "peak_rss_mb")
    quiet = [r["wall_difference_s"] for r in rounds if r["load_below_2"]]
    loads = [r[run][key] for r in rounds for run in ("a", "tags") for key in ("load_before", "load_after")]
    result = {
        "shape": shape,
        "rounds": rounds,
        "fewer_tags": {"tags": a.some, "run": fewer},
        "base_with_tags": base,
        "base_on_b": base_b,
        "median": {
            "a_cpu_s": of("a", "cpu_s"),
            "a_wall_s": of("a", "wall_s"),
            "tags_cpu_s": of("tags", "cpu_s"),
            "tags_wall_s": of("tags", "wall_s"),
            "cpu_difference_s": cpu,
            "wall_difference_s": median([r["wall_difference_s"] for r in rounds]),
            "a_peak_rss_mb": rss_a,
            "tags_peak_rss_mb": rss_tags,
            "rss_ratio": round(rss_tags / rss_a, 3),
            "load_average": {"min": min(loads), "median": median(loads), "max": max(loads)},
        },
        "cost_of_the_files_outside_the_target": {
            "b_cpu_s": of("b", "cpu_s"),
            "b_wall_s": of("b", "wall_s"),
            "b_peak_rss_mb": of("b", "peak_rss_mb"),
            "cpu_a_less_b_s": median([r["a"]["cpu_s"] - r["b"]["cpu_s"] for r in rounds]),
            "wall_a_less_b_s": median([r["a"]["wall_s"] - r["b"]["wall_s"] for r in rounds]),
        },
        "target": {
            "baseline": "a: the same project with no covers line",
            "cpu_holds": cpu <= LIMIT_SECONDS,
            "rounds_with_load_below_2": len(quiet),
            "wall_holds_in_each_such_round": all(w <= LIMIT_SECONDS for w in quiet) if quiet else None,
            "rss_holds": rss_tags <= RSS_RATIO * rss_a,
        },
    }
    t = result["target"]
    t["holds"] = bool(t["cpu_holds"] and t["rss_holds"] and t["wall_holds_in_each_such_round"] is not False)
    return result


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", default=BIN, help="the release binary of the branch")
    parser.add_argument("--base", help="the release binary of the base, for the comparison")
    parser.add_argument("--cases", type=int, default=600_000)
    parser.add_argument("--tags", type=int, default=2000)
    parser.add_argument("--some", type=int, default=500)
    parser.add_argument("--rounds", type=int, default=5)
    parser.add_argument("--limit", type=float, default=600.0, help="seconds for each run of the base")
    parser.add_argument("--load", action="append", choices=sorted(LOADS), help="default: each load")
    parser.add_argument("--work", default=os.path.join(ROOT, "bench", "work", "tool-bind"))
    parser.add_argument("--out", required=True)
    a = parser.parse_args()
    a.bin = os.path.abspath(a.bin)
    a.base = os.path.abspath(a.base) if a.base else None
    tool = sh(a.bin, "--version")
    version = tool.split()[1]
    result = {
        "measured": time.strftime("%Y-%m-%d %H:%M:%S %z"),
        "host": {
            "machine": platform.machine(),
            "system": "{} {}".format(platform.system(), platform.release()),
            "cpus": os.cpu_count(),
        },
        "tool": tool,
        "git": sh("git", "--version"),
        "cases": a.cases,
        "tags": a.tags,
        "limits": {"seconds": LIMIT_SECONDS, "rss_ratio": RSS_RATIO, "quiet_load": QUIET_LOAD},
        "loads": {},
    }
    for name in a.load or sorted(LOADS, key=lambda n: int(n[1:])):
        result["loads"][name] = measure(a, name, LOADS[name], version)
        m, t = result["loads"][name]["median"], result["loads"][name]["target"]
        print("{}: cpu difference {} s, rss ratio {}, holds {}".format(name, m["cpu_difference_s"], m["rss_ratio"], t["holds"]), flush=True)
    result["target_holds"] = all(load["target"]["holds"] for load in result["loads"].values())
    with open(a.out, "w", encoding="utf-8") as f:
        json.dump(result, f, indent=2, sort_keys=True)
        f.write("\n")


if __name__ == "__main__":
    main()
