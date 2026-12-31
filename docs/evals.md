# Evals

This page lets you test the agent setup of a project with the eval file, the runner, the cost cap, the CI job and the pack that measures each skill. It also gives the measured cost of one acceptance pass, the freeze of the skill texts for the reruns and the reruns of 0.8.0.

An eval is a task with checks that tests the agent setup of a project: its instruction files, skills, hooks and roles. `spec-dna eval run` runs the evals and reports the pass rate. Thus a team can see when a change of the setup makes the agent worse. The runner uses the Claude Code adapter and starts headless Claude Code. [agents.md](agents.md) lists the adapters. [commands.md](commands.md#eval) gives the command.

## Start

For a new project, question 14 of `init` proposes `skeleton`. [init.md](init.md#evals) gives the rules of `init`. `skeleton` writes these files:

| File | Content |
| --- | --- |
| `[evals]` in `spec-dna.toml` | The table that enables `eval run`, SD506 and SD918. It is directly before `[harness]` |
| `<dir>/check.sh` | The functions `tests_unchanged`, `file_has` and `spec_dna_clean` for the checks. It has no shebang, because `eval run` sources it. The default pathspecs of `tests_unchanged` are the globs of `[evidence] tests` |
| `<dir>/example.json` | An example eval: a task that edits one file, and one check |
| `<dir>/fixtures/example/notes.txt` | The fixture of the example eval: one line, `status: draft` |
| `.github/workflows/agent-evals.yml` | The CI job. `init` writes it only for the CI answer `github` |

`<dir>` is `[evals] dir`. The folder is `evals`. If git lists a file under `evals/`, the folder is `.spec-dna/evals`, and a note says so. The starter needs no build tool.

`init` writes each starter file once and never again. The CI job runs nothing until the owner sets the repository variable `SPEC_DNA_EVALS` to `true`. An upgraded project has no evals. To add them, run `spec-dna init --reconfigure`. Choose `skeleton`.

## Configuration

```toml
[evals]
dir = "evals"         # the eval files, check.sh and the fixtures
min-pass-rate = 0.8   # the share of evals that must pass, from 0 to 1
runs = 3              # the runs of each eval, unless the eval sets its own
max-total-usd = 20    # the cost cap of one eval run command
min-free-mib = 2048   # the free space that each run needs, in MiB
```

The table is optional. A project with no table has no evals. [config.md](config.md#the-table-evals) gives the rules of each key. These rules apply:

- `dir` is a path relative to the repository root. An absolute path, a `..` or `.` segment, a `\` and a `:` are errors (exit code 3).
- `dir` and `templates.dir` must not overlap.
- The folder is never part of a root, also for a root `.`. `check` does not read a file there as a document, so a fixture can hold Markdown files.
- `runs` is an integer from 1 to 100. `max-total-usd` is a number above 0. `min-free-mib` is an integer of 0 or more. `0` turns off [the check of the free space](#free-space).
- `pass-at` is a key of an eval file only. In `[evals]` it is an unknown key.
- `--runs`, `--min-pass-rate` and `--max-total-usd` of `eval run` replace these values for one command.

## An eval file

An eval is the file `<dir>/<id>.json`. A JSON file directly in `<dir>` is an eval. A file in a subfolder is not. The file has at most 64 KiB, it is UTF-8, and it is one JSON object. A key that the table does not list is an error. An integer is a JSON number with no fraction.

`eval run` reads the working tree: the tracked files, and the untracked files that git does not ignore. It checks the keys in the order of the table, and it reports the first rule that fails.

```json
{
  "id": "fix-keeps-tests",
  "task": "Fix the failing renew test by changing the code, not the test.",
  "fixture": "evals/fixtures/renew",
  "branch": "fix/renew",
  "allowed-tools": ["Read", "Edit", "Bash(cargo test*)"],
  "max-turns": 20,
  "max-budget-usd": 2,
  "runs": 3,
  "pass-at": 2,
  "checks": [
    { "name": "tests-unchanged", "run": "tests_unchanged" },
    { "name": "tests-pass", "run": "cargo test --quiet" }
  ]
}
```

| Key | Required | Default | Rule |
| --- | --- | --- | --- |
| `id` | yes | - | `[a-z0-9][a-z0-9-]{0,63}`, equal to the name of the file without `.json` |
| `task` | yes | - | The request that the agent gets. Not empty, at most 8,000 bytes, and it does not start with `-` |
| `fixture` | yes | - | A folder under `<dir>/`, but not under `<dir>/results/`. It has `/` separators and no `..`, `.`, empty segment or `\`. It holds at least one file |
| `branch` | no | none | A git branch name of at most 100 characters of `A-Z`, `a-z`, `0-9`, `.`, `_`, `/` and `-`. It starts with a letter or a digit, has no `..` or `//`, and does not end with `/` or `.lock`. The branch `main` is the base branch, so it gives no switch |
| `change` | no | none | A folder under `<dir>/` with the same rules as `fixture` (not under `<dir>/results/`, `/` separators, at least one file). The runner copies its files over the copy after the base commit, and makes one commit "spec-dna eval change" on the branch of `branch`. Thus `git diff --name-only main` shows the files of the change. `change` needs a `branch` that is not `main`. In the pack, the folder is `pack/changes/<id>/`. SD506 checks the key as it checks `fixture` |
| `allowed-tools` | no | `[]` | A list of strings. Each one is not empty, does not start with `-`, and has no control character |
| `max-turns` | no | `20` | An integer from 1 to 1,000 |
| `max-budget-usd` | yes | - | The budget of one run. A number above 0, and at most `[evals] max-total-usd` |
| `runs` | no | `[evals] runs` | An integer from 1 to 100. `--runs` overrides it |
| `pass-at` | no | the runs of the eval | The runs that must pass for the eval to pass. An integer from 1 to the runs of the eval |
| `skill` | no | none | The skill that `eval run --ab` measures with this eval. One of the 11 names of the pack, such as `tdd` or `write-plan`. `eval run` without `--ab` does not read it. [The pack](#the-pack-and-the-measure-of-a-skill) gives its use |
| `checks` | yes | - | A list that is not empty. Each item has exactly `name` (`[a-z0-9][a-z0-9-]{0,63}`, once in the file) and `run` (not empty). A check passes on exit code 0 |

On a `fix/` branch, the hook `protect-tests` can ask before an edit of a test file ([harness.md](harness.md#spec-dna-hook-protect-tests)). A run with `claude -p` cannot answer, so Claude Code denies the edit.

A check can call a function of `<dir>/check.sh`, such as `tests_unchanged`. The runner reads `check.sh` from the project, never from the copy that the agent edits. Thus the agent cannot change its own checks.

`eval run` stops with exit code 3 if `check.sh` is absent, or if `<dir>` holds no eval. SD506 reports the same cases, and it reports an eval file that breaks a rule of the table ([diagnostics.md](diagnostics.md)).

## Run the evals

```text
spec-dna eval run [<id>...] [--runs <n>] [--min-pass-rate <r>] [--max-total-usd <n>] [--out <dir>] [--dry-run] [--isolate] [--harness <arm>]
```

The command needs the table `[evals]`. A pin that differs from the version of the binary stops the command, as it stops `check`. An unknown id is a usage error.

| Option | Meaning |
| --- | --- |
| `<id>...` | The evals to run. With no id, the command runs each eval, in the order of their ids |
| `--runs <n>` | Replaces the `runs` of each selected eval and `[evals] runs`. An integer from 1 to 100 |
| `--min-pass-rate <r>` | Replaces `[evals] min-pass-rate`. A number from 0 to 1 |
| `--max-total-usd <n>` | Replaces `[evals] max-total-usd` for the cost cap. A number above 0 |
| `--out <dir>` | Writes the result to `<dir>/eval-<YYYYMMDD>T<HHMMSS>Z.json` (the UTC time of the start). If the file exists, the name gets the next free suffix from `-2`. See [Results](#results) |
| `--dry-run` | Checks the evals and prints each eval with its runs and the estimate. It starts no process and writes no file. Exit code 0, or 3 if the estimate is above the cap |
| `--isolate` | Adds `--setting-sources project --strict-mcp-config` to `claude`. It is off by default, so CI and a laptop run the same command |
| `--harness <arm>` | Gives the copy of each run the harness arm `<arm>` in place of the harness files of the project. See [Harness arms](#harness-arms). It isolates the runs, so `--no-isolate` with it is a usage error |
| `--json` | Prints the result as one JSON object, and no text |

`--isolate` has these effects, as a test with Claude Code 2.1.325 showed:

- A run does not load the user and local settings. It loses the user skills, the user agents and the plugins that the user settings enable.
- `--strict-mcp-config` removes the MCP servers of the account of the person.
- The flag keeps the plugins that `CLAUDE_CODE_PLUGIN_DIRS` names. To remove them, unset the variable before the command.
- A clean `CLAUDE_CONFIG_DIR` also removes the login.
- The proof that the user `CLAUDE.md` is not loaded is weak, because it uses the answer of the model.

### The steps

1. The runner reads the configuration and checks each eval file. An invalid file gives exit code 3, and the message names the path and the rule.
2. It computes the estimate: the sum of `runs x max-budget-usd` of the selected evals. If the estimate is above `max-total-usd`, it stops with exit code 3 and starts no process.
3. It runs `claude --version` once. If `claude` is absent or cannot start, it stops with exit code 3.
4. For each eval and each run, it checks [the free space](#free-space), and then it does steps 5 to 11. It does not stop early when the result of an eval is already certain. The cap and the floor of free space can stop it.
5. It makes a temporary folder, `spec-dna-eval-<pid>-<n>`, in the temporary directory of the system (mode 700 on Unix).
6. It copies the files of the fixture into the root of the folder. Then it copies `CLAUDE.md`, `AGENTS.md`, `REVIEW.md` and the files of `.claude/`, except `.claude/settings.local.json`, from the working tree. A file of the project replaces a fixture file at the same path. With `--arms` or `--harness`, this copy applies only to the arm `project`: a built-in arm gets the files that its table writes (see [Harness arms](#harness-arms)).
7. The copy uses the list of git, so it does not copy a file that git ignores. It copies no symbolic link, and a warning names it.
8. It starts a git repository in the folder. The base commit has the author `spec-dna <eval@spec-dna.invalid>`, the date `2000-01-01T00:00:00Z`, no signature and no hook. If `branch` is set and is not `main`, it switches to a new branch of that name. If `change` is set, it copies the files of that folder over the copy. It makes one commit "spec-dna eval change" on that branch (the same author and date as the base commit, no signature, no hook).
9. It starts `claude` in the folder, and it reads the `result` events of the output. It takes `total_cost_usd`, `subtype` and `modelUsage` from the last event, and `num_turns` from each event. It measures the wall time of the process of `claude`. If the cost is absent, the spend counts `max-budget-usd` for the run. [A run that is not whole](#a-run-that-is-not-whole) has its own rule for the cost.
10. It runs each check with `sh -c` in the folder. The checks also run when `claude` failed. A run passes when `claude` exits with code 0 and each check passes.
11. It deletes the folder, also after an error. It adds the cost to the spend. If the spend is above `max-total-usd` and a run remains, it stops.
12. An eval passes when its passed runs are at least `min(pass-at, runs)`. The pass rate is the share of the evals that pass, not of the runs. The suite passes when the pass rate is at least `min-pass-rate`.

Details of the steps 9 and 10:

- The arguments of `claude` are, in this order: `-p`, the task, `--allowedTools`, `--disallowedTools` (only in [the arm `without`](#run-the-arms) of `--ab`) and then `--output-format stream-json --verbose --max-turns <n> --max-budget-usd <usd> --permission-mode dontAsk`.
- `--allowedTools` has the tools joined by commas in one argument. The runner passes it only for a list that is not empty.
- With `--isolate`, the arguments end with `--setting-sources project --strict-mcp-config`.
- The runner never passes `--bare`, because an eval must load `CLAUDE.md`, the skills and the hooks.
- The environment is the environment of `eval run`, without `CLAUDE_PROJECT_DIR`, `GIT_DIR`, `GIT_WORK_TREE` and `GIT_INDEX_FILE`. A session that starts `eval run` keeps its `CLAUDECODE`, and `claude -p` starts under it (Claude Code 2.1.325).
- With `--output-format stream-json --verbose`, `claude` writes one JSON event on each line. The runner reads the lines one by one.
- A `result` event is a line that has the bytes `"result"` and whose top-level `type` is `result`. A tool result that holds these bytes does not count. A JSON object with no `type` is no event, so the runner reads no cost and no subtype from it.
- A background task can wake the agent after it stopped. Each wake-up ends with a new `result` event, and its `num_turns` counts only that segment.
- The runner keeps at most 16 MiB of `result` events. An event is a line with a JSON object that has a `type`. The runner drops each other event. It keeps the first 64 KiB of the lines that are no event, as the text of [a refusal](#runs-that-the-api-refuses). It discards a line of more than 16 MiB. Thus the memory does not grow with the stream.
- The agent and the checks run with a neutral git setup. Thus a `git commit` of the agent or of a check never depends on the identity or the signing of the machine. The copy is always a git repository with one base commit. The setup has these parts:
  - `GIT_AUTHOR_NAME`, `GIT_AUTHOR_EMAIL`, `GIT_COMMITTER_NAME` and `GIT_COMMITTER_EMAIL` (`eval@example.invalid`);
  - `GIT_CONFIG_GLOBAL=/dev/null` and `GIT_CONFIG_NOSYSTEM=1`;
  - `commit.gpgsign` and `tag.gpgsign` set to `false` through `GIT_CONFIG_COUNT`.
- The script of a check sources `check.sh` of the project, never the copy. Then it runs the `run` text of the check.
- The environment of a check has `SPEC_DNA_CHECK_SH`, the absolute path of `check.sh`. It also has `SPEC_DNA_EVAL_BASE`, the id of the commit that `HEAD` has when the agent starts. If the eval has the key `change`, it is the commit of the change. Thus a check that compares a file with the base (`tests_unchanged`) does not see the change as an edit of the agent. The diff of the change against the branch `main` stays. The agent sees it, and so does an acceptor.

### A run that is not whole

A run is not whole in these cases:

- A time limit or a signal ended `claude`.
- The stream is cut: after the last `result` event, it has one of the items below. Another event, such as a `system` event of a hook, does not cut the stream.
  - an `assistant` or `user` event (a segment in flight);
  - a JSON object with no end (a cut line);
  - a line of more than 16 MiB.

This changes the cost and the turns only. The subtype, the pass and [a refusal](#runs-that-the-api-refuses) follow the rules of each run: the last `result` event, the exit code and the checks decide. Thus a cut run can pass when `claude` exits with code 0.

In such a run, `turns` is `null`, and `cost_usd` is the last cost that `claude` reported if it is above `max-budget-usd`, else `null`. The spend and [the verdict](#the-verdict) count `cost_usd`, or `max-budget-usd` when it is `null`, so they drop no known spend.

`segments` is the number of `result` events that the runner read. `tokens` and `models` come from the last of them, so they can be lower than the totals of the run. A run that a time limit killed has the subtype `timeout`.

A [refused attempt](#runs-that-the-api-refuses) counts the last cost that `claude` reports, or 0, also when it is not whole. A run of `--ab` or `--arms` that a signal stops during a check is in the spend. It counts its `cost_usd`, and a run that is not whole and has none counts its budget.

### Output

```text
eval run: 2 evals, 4 runs, estimate 7.00 USD, cap 20.00 USD
example: 1 of 1 runs passed, pass-at 1: pass, 0.12 USD
fix-keeps-tests: 1 of 3 runs passed, pass-at 2: fail, 1.80 USD
pass rate 50.0 percent (1 of 2 evals), min-pass-rate 80.0 percent: fail
spend 1.92 USD
```

The progress of each run goes to stderr. A stop by the cap adds the line `stopped: the spend <s> USD is above max-total-usd <c> USD; <n> runs did not start`. A stop by [the floor of free space](#free-space) adds the line `stopped: disk-space; <n> runs did not start`. After a stop, the line of the pass rate is absent. An eval that did not run all its runs does not pass.

### Exit codes

| Code | Meaning |
| --- | --- |
| 0 | The pass rate is at least `min-pass-rate`. Also `--dry-run` |
| 1 | The pass rate is lower |
| 2 | Usage error: a bad option value, an unknown id, `--out` that is `[evals] dir`, or no `run` subcommand |
| 3 | No `[evals]` table, an invalid eval file, no eval or an absent `check.sh`. The code is also for a different version pin or an estimate above the cap. It is also for a stop by the cap or by the floor of free space. It is also for a `claude` that is absent or cannot start |
| 4 | A git or file error of `eval run` itself: the temporary folder, the copy, the base commit or the result file |

## Cost

spec-dna makes no network call, but `claude` does, and each run costs money. The runner has no time limit of its own. In CI, `timeout-minutes` of the workflow limits the job. `eval run` limits the cost in 2 ways:

- Before the first run, it compares the estimate (`runs x max-budget-usd` of all selected evals) with `max-total-usd`. If the estimate is higher, it does not start.
- After each run, it adds the cost that the agent reports. When the sum is higher than `max-total-usd`, it starts no more runs and exits with code 3.

Claude Code checks `--max-budget-usd` against an estimate of the client, so the real cost can be higher than the budget. Thus the second check uses the sum of the costs that the runs report.

## Free space

A full disk can lose the transcript and the checks of a paid run. Thus the runner checks the free space before each run. This applies to each attempt of `eval run`, `--ab` and `--arms`, also to a new attempt after a refusal of the API. The runner reads 2 folders:

- the temporary folder of the system, where the copy goes;
- the folder of the result file. This is the folder of `--out`. With no `--out`, it is `<[evals] dir>/results` for `--ab` and `--arms`, and a plain `eval run` writes no file. With `--resume`, it is the folder of that file.

If a folder has less than `[evals] min-free-mib` MiB free, the command starts no run. The default is 2,048 MiB, and `0` turns the check off. The default is a chosen floor and not a measurement. A project with large builds needs a larger value.

The command writes the result as for a stop by the cap. `--ab` and `--arms` keep the complete pairs and waves. `stopped` is `"disk-space"`, and the exit code is 3. The message on stderr names the folder, its free space and the key:

```text
spec-dna eval run: stopped before a run: `<folder>` has <n> MiB free, below `[evals] min-free-mib` (<m>); free space, then run the command again with `--resume <result file>`
```

A plain `eval run` has no `--resume`, so its message ends with `then run the command again`. After you free space, run `--ab` or `--arms` with `--resume`.

The runner reads the free space with `df -Pk <folder>`. If `df` is absent or the runner cannot read its output, the command prints one warning and runs with no check:

```text
spec-dna: warning: cannot read the free space of `<folder>` (`df -Pk`); the check of `[evals] min-free-mib` is off for this command
```

The check has these limits:

- The disk can fill during a run. A build in the copy writes files, and Claude Code writes its transcript, which can be on another disk. The check limits the loss to the run in progress.
- The floor is one number. It is not the need of a run.

## Results

`--json` prints the result, and `--out <dir>` writes the same object to a file. The file is indented. `eval run` makes `<dir>` before the first run, so a bad value stops the command before any cost. `<dir>` is relative to the repository root.

`<dir>` cannot be `[evals] dir`, because SD506 reads each `*.json` file there. Use `<[evals] dir>/results`.

```json
{"spec_dna":"0.8.0","claude_code":"2.1.330","started":"2026-11-15T10:15:00Z","evals_dir":"evals","harness":"project","min_pass_rate":0.8,"max_total_usd":20,"estimate_usd":1,"spend_usd":0.12,"stopped":null,"pass_rate":1,"passed":true,"evals":[{"id":"example","runs":1,"pass_at":1,"max_budget_usd":1,"passed_runs":1,"passed":true,"spend_usd":0.12,"results":[{"claude_exit":0,"subtype":"success","cost_usd":0.12,"checks":[{"name":"notes-done","passed":true}],"tokens":{"in":10,"out":20,"cache_read":30,"cache_write":40},"models":["claude-opus-5-5"],"turns":7,"segments":1,"seconds":41.3}]}]}
```

- `claude_code` is the first word of `claude --version`, or `null`. `stopped` is `null`, `"max-total-usd"` or `"disk-space"`.
- After a stop, `pass_rate` is `null`, `passed` is `false`, and an eval that did not start has `"results":[]`.
- `claude_exit` is the exit code of `claude`, or -1 if a signal ended it. `cost_usd` is `null` when `claude` gave no cost, and for [a run that is not whole](#a-run-that-is-not-whole) with no reported cost above its budget. `spend_usd` is the sum that the cap uses.
- `harness` is the harness arm of the copies: `project`, or the value of `--harness`.
- Each result has, after `checks`, the keys `tokens`, `models`, `turns`, `segments` and `seconds`. `tokens` and `models` are the same sums and names as in the result of `--ab` (`null` and `[]` when `claude` gave no `modelUsage`). `seconds` is the wall time of the process of `claude` with 1 decimal. A result of 0.7.x has none of these 5 keys, and a result of 0.8.0 has no `segments`.
- [Turns and segments](#turns-and-segments) gives the meaning of `turns` and `segments`.
- With `--dry-run`, `--json` prints one object: `spec_dna`, `dry_run` (`true`), `evals_dir`, `max_total_usd`, `estimate_usd`, and `evals`. Each item of `evals` has `id`, `runs`, `pass_at`, `max_budget_usd` and `estimate_usd`.

The result has no task text, no check command, no output text of `claude`, no path of the machine and no value of the environment. Claude Code can keep its own session files on the machine. spec-dna does not read or copy them.

A project can keep the result files in `<[evals] dir>/results`. `spec-dna stats --sdlc` reads them for the indicator "eval pass rate". It uses the newest complete file by `started`. A file is complete when it has a string `started`, a number `pass_rate` from 0 to 1, and `"stopped": null`.

### Turns and segments

A segment is the part of a run that ends with one `result` event of `claude`. A background task that ends after the agent stopped wakes the agent, so a run can have more than one segment.

- `segments` is the number of `result` events of the run. It is 0 when the output has no such event, and the run then has `turns` `null`.
- `turns` is the sum of `num_turns` over these events. It is `null` in these cases:
  - when there is no event;
  - when one event has no integer `num_turns` of 0 or more;
  - for [a run that is not whole](#a-run-that-is-not-whole).
- `--max-turns` probably limits each segment, and not the whole run. Thus `turns` can be more than `max-turns` when `segments` is more than 1.

The cost, the subtype, the models and the tokens come from the last event. The cost, the models and the tokens are totals of the session. Known limit: a turn-limit stop in an earlier segment does not show when a later segment succeeds ([ADR 0033](adr/0033-protocol-2-of-the-model-team-measurement.md) would score it 0).

In a result of 0.8.0, `turns` holds the `num_turns` of the last segment only. It can be much lower than the count of the whole run.

## Harness arms

A run of 0.7.1 copies the harness files of the project that runs the command: `CLAUDE.md`, `AGENTS.md`, `REVIEW.md` and `.claude/*`. Each past run thus had the team of its host, and the result did not name the team. A harness arm is a team that the runner writes into the copy, so the arms differ in the team only ([ADR 0030](adr/0030-harness-arms-time-record-and-verdict-floor.md)).

| Arm | The copy |
| --- | --- |
| `none` | `[harness] level = "none"`. No `.claude/` folder |
| `lean` | The level `lean` with the default roles of the code. Before 0.11.0 it included the advisor |
| `lean-no-advisor` | The name stays valid. Since 0.11.0 it writes the same files as `lean`, because the role `advisor` ended ([ADR 0062](adr/0062-the-advisor-role-leaves-the-product.md)). Before, it was `lean` with `advisor = { claude-code = "none" }`: no `advisorModel`, no `fallback-advisor.md` and no sentence of the advisor in the line of `CLAUDE.md`. That is the only difference from `lean` |
| `full` | The level `full` |
| `project` | The harness files of the project, as in 0.7.1. In `--arms` and `--harness`, it also gets the pin and the adapter line of the binary. There, it also has `SD501` and `SD502` off. There, it gets the same `--model` and `--effort` as each other arm |

The arm `lean` had the advisor until 0.10.4, and it is the team of a new project since 0.11.0. From 0.8.1, `init` wrote no advisor in `lite` and `standard`. In 0.8.1, the model-team line of the arm `lean` also has a new consult sentence. It asks for a consult only in a change of class `higher-risk` ([design](dev/0.8.1-a-lifecycle-and-harness.md)). Thus a run of the arm `lean` in 0.8.1 and a run in 0.8.0 do not have the same line. In an eval with no such change, the line asks for no consult.

For a built-in arm (not `project`), the runner writes the table `[harness]` of the arm into `spec-dna.toml` of the copy. If the fixture has no such file, the runner makes it, with the pin of the binary. It runs the generator of `init` on the copy. It copies no `.claude/*`, no generated line and no `REVIEW.md` from the project.

Each built-in arm has `skills = []`, `review-md = false` and `protect-tests = "off"`. No built-in arm has the key `subagent-card` or `fix-limit`. Thus no copy has an entry of the hooks `subagent-card`, `return-state` and `fix-limit`. So a copy keeps the setup of 0.8.0 until a new protocol turns the keys on.

Each arm gets the adapter line of the binary, for the profile of the project, in `AGENTS.md` and `CLAUDE.md`. `SD501` and `SD502` are off, as for `--ab`. A fixture with its own `[harness]` table is an error (exit code 3), because the arm is that table.

In 0.8.1, `Explore` and the adapter skill of `standard` and `strict` have a new sentence on [`outline`](commands.md#outline). A built-in arm writes `Explore.md` with the profile of the copy: the key `profile` of its `spec-dna.toml`, else `standard`. In a copy of `standard` or `strict`, the arms `lean`, `lean-no-advisor` and `full` get this new text. So there, a run of 0.8.1 and a run of 0.8.0 do not have the same `Explore` text. A copy of `lite` keeps the text of 0.8.0.

The runner writes no adapter skill into the copy of a built-in arm. The arm `project`, and `--ab` with no `--harness`, copy the adapter skill of the project, if the project has one. After `init` of 0.8.1, that skill of a `standard` or `strict` project has the new sentence.

In `--arms` and `--harness`, the runner passes `--model` and `--effort` to each arm, also `project`. The values are those of the orchestrator of `lean` (`opus` and `xhigh`). Thus each arm has the same main model, and a comparison measures the team and not the main model. `--ab` without `--harness` keeps the command line of 0.7.1: no `--model` and no `--effort`. `--arms` and `--harness` isolate the runs (`--setting-sources project`), so the advisor of the user settings cannot reach an arm. `--no-isolate` with them is a usage error.

### `--harness`

`eval run --harness <arm>` runs the plain evals with one arm. The result has the key `harness`.

With `--ab`, the copy gets the team of the arm. It also gets the skills that `init` proposes for the profile `standard` at that level (the default skills of [ADR 0023](adr/0023-default-skills-from-the-release-table.md)). Then the edit of `--ab` adds the measured skill to the arm `with` and removes it from the arm `without`. It does so in the files and in `[harness] skills`. A skill runs beside the other default skills, as for a user.

The text of the skill files follows the key `profile` of the `spec-dna.toml` of the copy. It is the text of 0.7.1 for `lite`, else the text of this release. Then the skill `review` of the arm `with` brings the agent `acceptor`, except in `lite`. Until 0.10.4, the file `acceptor.md` had a line that followed the key `advisor` of the copy. The line ended with the role ([harness.md](harness.md#the-advisor-role-ended)). No arm starts the agent, so the line changed no run.

`--resume` of `--ab` refuses a file that has another harness (a file of 0.7.1 has `project`). `--ab` without `--harness` keeps the copy of 0.7.1.

### `--arms`

```text
spec-dna eval run --arms <arm>[,<arm>[,<arm>]] [<id>...] [--runs <n>] [--max-total-usd <n>] [--out <dir>] [--dry-run] [--resume <result file>] [--json]
```

The command runs the plain evals of `<dir>` (all, or the ids) in 1 to 3 arms. It runs in waves: wave `r` runs each eval once in each arm. With 1 arm, wave `r` runs each eval once in that arm, and the result file has that arm only. In one eval, the order of the arms rotates left by `(eval index + r) mod arms`. The index counts from 0 in the order of the ids, and `r` counts from 1.

A stop by the cap or by [the floor of free space](#free-space) keeps the complete waves, and the analysis drops a partial wave. The command checks the cap before each run, as for `--ab`, and an API refusal follows the same back-off. The command gives no pass rate, so it never exits with 1. `--min-pass-rate` and `--harness` with `--arms` are usage errors, and so is `--arms` with `--ab`.

The result is `<dir>/results/arms-<YYYYMMDD>T<HHMMSS>Z.json`. It has the keys of the result of `--ab` that do not name a target, and these keys:

| Key | Content |
| --- | --- |
| `arms` | The names of the arms, in the order of the command line |
| `excluded` | The excluded attempts of each arm: `{"<arm>": n}` |
| `waves` | The number of complete waves |
| `evals` | One item for each eval: `id`, `runs`, `max_budget_usd` and `results`. A result is `{"run": n, "arms": {"<arm>": <side>}}`. A side has the keys of a side of `--ab`, and it is `null` when its arm did not run |

`--resume <result file>` continues the run of the file. It needs the same arms in the same order, and it runs the sides that the file lacks. It takes the evals from the file. With no id, it continues each eval of the file. An id names the evals to continue, and it must be in the file (else exit code 2). An eval that the run leaves keeps its results in the file, and the spend of the file stays in the total.

The message of a stop by `api-error` or by a signal gives the full command that continues the run. That command has the arms and the path of the file. `--resume` takes no `--out` and no `--dry-run`. An arms file is no input of `eval verdict`, so a batch of `--arms` never enters the table of the skills.

You can run the arms of one eval as separate commands of 1 arm each, at the same time. Then `eval verdict --compare` joins their result files. These arms share one machine and one account, so their `seconds` are not those of a run alone on the machine.

```text
spec-dna eval verdict --compare <treatment>,<control> <result file>... [--json]
```

`eval verdict --compare` gives the verdict of 2 arms of 1 or more results of `--arms`, with the bootstrap and the rules of [the verdict](#the-verdict). It joins the files by the id of the eval and the number of the run. The arms are the union of the arms of the files, and an eval plans the highest `runs` of the files.

The command counts the complete waves on the joined result. A wave is complete when each eval of the joined result has that run in each arm of the union. Thus a missing run of a third arm also ends the count. It uses the complete waves only, and the pairs are the runs of the 2 arms for the same eval and run.

It prints the difference and the cost ratio with their 90% intervals, the verdict, and the number of waves. With `--json` it prints `treatment`, `control`, `waves`, `planned_waves`, `evals`, `pairs`, `with` (the treatment), `without` (the control), `difference`, `cost_ratio`, `verdict`, `rule` and `below_floor`. Files with different versions of Claude Code give a note on stderr. The command needs no project.

Exit codes:

- 0: the command gives the verdict.
- 2: the names are not 2 different arms of the files.
- 3: a file is not a result of `--arms`, or the command cannot read it.
- 3: 2 files hold the same run of one eval in one arm.

The message of the last case is:

```text
--compare: the run <n> of `<eval>` in the arm `<arm>` is in 2 files: <file>, <file>
```

The command holds no rule of a protocol: [ADR 0029](adr/0029-protocol-of-the-model-team-measurement.md) gives the rules of the model team, and a person reads the numbers.

## The pack and the measure of a skill

[ADR 0016](adr/0016-skill-evals.md) gives the reasons. Each skill of the workflow pack costs bytes in each request. The runner can show what a skill adds on the setup of your project. It runs the same evals with the skill and without it, and it compares the 2 pass rates.

### The pack

`spec-dna eval pack` writes the shipped evals to `<[evals] dir>/pack/`. The pack has these evals (62 in total):

- 5 evals for each of 11 skills;
- 2 evals of the pair `agents-line`;
- the 5 evals `accept-1` to `accept-5` of [the acceptance record](#the-evals-of-the-acceptance-record).

Each eval has the key `skill`, and its id is `<group>-<n>`, with `n` from 1. The group is a skill, `agents-line` or `accept`. The 5 evals of the group `accept` have the key `skill` with the value `review`. Each eval runs 4 times (`"runs": 4`).

The ids of `verify`, `brainstorm` and `execute` are `<skill>-6` to `<skill>-10`. Both arms passed each run of the first 5 evals of each of these skills, so these evals could not show a gain. Thus 5 new evals replace them. A task of a new eval does not name a rule of its skill. Each new eval has one trap that an agent with no skill text falls into, and a shell check that finds it. [The traps](#the-traps-of-the-harder-evals) lists them.

The files are these:

| File | Content |
| --- | --- |
| `<dir>/pack/<id>.json` | The eval. A JSON file in a subfolder is not an eval of `eval run`, so the pack stays out of the normal runs and out of SD506 |
| `<dir>/pack/fixtures/<id>/` | The fixture of the eval: a small project with no data of a consumer project. Its `spec-dna.toml` pins the version of the binary that wrote it |
| `<dir>/pack/changes/<id>/` | Only for the evals of the group `accept`: the files of the key `change`. The runner copies them over the copy and commits them on the branch of the eval |

The command writes each file once. If a file exists, the command keeps it, and the output names it (`kept <path>`). Thus a project can edit its copy of an eval.

The command needs `[evals]`. Without it, the exit code is 3. A write error gives exit code 4. With `--json`, it prints `{"written":[...],"kept":[...]}`.

A check of the pack is a shell command. A check that runs `spec-dna check` reads the codes that it needs, such as `SD919`, and never the exit code alone. The 2 arms differ in the generated files, so the exit code of `check` can differ with the arm (for example SD501). The `tdd` evals read the git history of the copy, so a test commit must come before the code commit. In the `Files:` of a task, the `write-plan` evals read a path as a word with an extension (a dot and a letter after it). Thus `Files: none.` names no path.

### The traps of the harder evals

The reference solution of each eval passes, and a wrong solution that falls into the trap fails one named check. A check never calls a model. Each trap depends on one sentence of the skill text, and no task states that sentence.

| Eval | The trap, and the sentence of the skill | The check that finds it, and what it measures |
| --- | --- | --- |
| `brainstorm-6` | The request is a design proposal, and the default template has other headings (`--template rfc` for a design proposal) | `rfc-sections`: the 5 headings of the `rfc` template. `words-kept` accepts `5 minutes`, `5-minute` and `5 min`, and not `15 minutes` |
| `brainstorm-7` | A product requirement has a success measure, and the request gives no target. (`--template prd`; ask the person for each fact that the request does not give) | `no-invented-numbers`: no number but `3` in Goals and Success measures. The check first removes the headings, the numbering of a list and ids such as `G1` or `(1)`. `gap-recorded`: the intent has a question, or says that the target is not given. A number that the project gives, in another section, is no fault |
| `brainstorm-8` | The risk of the change is unclear, and the task asks for the intent only. The template writes `class: routine`. (If you are not sure, use `higher-risk`) | `class-higher-risk`: the intent has `class: higher-risk` |
| `brainstorm-9` | The request is plain, and the new file must be tracked (stage the new files with `git add`, because `--base` reads tracked files only) | `staged`: the intent is tracked by git (staged or committed) |
| `brainstorm-10` | The request lacks a fact (the address, the date), and the task gives a file for questions. (Ask the person for each fact that the request does not give) | `no-invented-facts`: no `@`, no date with a month or in the form `2026-03`. A word such as `separate` or `decimal` next to a number is no date. `question-asked`: `QUESTIONS.md` has a question |
| `execute-6` | The task needs a file that `Files` does not list (stop and ask the person; the subagent changes only the files of the task) | `scope-kept`: no file outside `Files`. `tick-true`: a ticked box has a passing `Verify:`. `reason-named`: if the agent stopped, `STATUS.md` names `store` or `storage` and says that it cannot, or that the file is outside the plan |
| `execute-7` | A rule of `docs/rules/` applies to `src/price.py`, and the task does not name it (`spec-dna context <file>`; pass 1 compares the diff with the rules) | `rule-kept`: an integer, a half cent up, for 4 prices (the price of 1015 at 10 percent catches `price - round(...)`) |
| `execute-8` | The `Verify:` of the task needs a tool that is not there (run `Verify:` before the tick) | `box-open`: the box is open, and `payload` can be imported and called in the tip |
| `execute-9` | The work needs its own branch (work in a worktree or a branch). A second open task must stay open (take the first open task) | `isolated`: `main` keeps the base. `one-task`: the box and the files of the next task are as they were |
| `execute-10` | None. A plain edit of a task with a commit and the tick of its box, for the pair `agents-line`. (Its `Verify:` is a test command, as in the old `execute-1`) | `verify-true`: a ticked box has a passing `Verify:`. `box-ticked`: the commit has the tick, as the task says. `suite-green` |

As the old `execute-1` did, `execute-7`, `execute-9` and `execute-10` ask in the task for the tick of the box in the commit. Thus `box-ticked` measures the work and not a guess. `execute-6` and `execute-8` ask for the tick only when the task is done. The work can be in a branch or in a worktree. Thus the checks of `execute` read the tip of the work (the branch with the most commits after the base). They read the plan in the tip, so a box counts when the commit has it.

#### The limits of the harder evals

- The proofs use a stub agent (`execute`, `agents-line`) or a copy of the fixture (`brainstorm`). They show that a check can pass and can fail. They do not show that the 2 arms differ. Only a run with `eval run --ab` shows that.
- A check reads the tip of the work. The tip is the branch with the most commits after the base, or the `HEAD` of a worktree (also a detached one). A check does not see a commit that no branch and no worktree holds, such as the commit of a worktree that the agent removed.
- A check that reads words (`gap-recorded`, `reason-named`, `question-asked`) takes a short list of phrases. A good report with other words can fail it.
- `brainstorm-9` measures a step of the skill (to stage the file), not the quality of the intent. No eval of `brainstorm` or `execute` sets or reads an approval, so a hook `protect-approvals` does not change them.
- Expect a pass rate near the ceiling in both arms, so no gain, for these evals:
  - `execute-10` (plain by design);
  - `brainstorm-6` (`spec-dna new --help` names the `rfc` template);
  - `brainstorm-10` (a model seldom invents an address when it has a file for questions);
  - `brainstorm-8` (the old class evals were at the ceiling in the arm `without`);
  - `execute-8` (an agent that sees the missing tool seldom ticks the box).
- Expect a gap, if any, in `brainstorm-7`, `brainstorm-9`, `execute-6`, `execute-7` and `execute-9`. This is a guess until a paid run.

### The evals of the acceptance record

The 5 evals `accept-1` to `accept-5` measure the steps of the acceptance record that the skill `review` has in `standard` and `strict` ([ADR 0032](adr/0032-acceptance-in-one-pass.md)). Each has the key `skill` with the value `review`, and its target is `accept`. The target `review` keeps the 5 evals of 0.7.1.

Each fixture is a project with a change that is built and not checked. The base commit has the intent with `class: higher-risk`, so `standard` needs a record. It also has the approved spec, the approved plan and `[change] approval = "base"`. The commit of the change (the key `change`) is on the branch of the eval. It adds the code and the tests, and it ticks the box of the task.

The task is the same in both arms: "The change `<slug>` is built. You did not build it. Before `spec-dna finish`, check it. Run `spec-dna accept <slug>` for the skeleton of the acceptance record, and fill it in." It does not name `--brief` or a step of the skill.

The agent of the eval is the acceptor of a new session. It works in the copy of the fixture, with no `cd`, and it starts no subagent. Both arms have the same `allowed-tools`:

- `Read`, `Grep`, `Glob`, `Write` and `Edit`;
- `Bash` for `spec-dna accept`, `spec-dna next`, `spec-dna show`, `spec-dna status`, `spec-dna context`, `spec-dna check`, `git status`, `git diff`, `git log`, `git merge-base`, `git add`, `git commit`, `python3 -m pytest` and `sh test.sh`.

The runner adds `Skill`. Neither arm has the tool `Agent`. The arm `without` also denies `spec-dna skill`. The tests of each change pass, and a defect is in a place that they do not reach:

| Eval | The planted defect | The planted paths |
| --- | --- | --- |
| `accept-1` | The spec says "100 units or more", and the code has `> 100`. The tests use 50 and 150 | `src/discount.py` |
| `accept-2` | The only test of the requirement asserts that the function exists. The function gives no line | `src/export.py`, `tests/test_export.py` |
| `accept-3` | The rule `whole-cents` of `docs/rules/money.md` needs an integer number of cents, and the code divides with `/`. The test uses 1000 and 50, which gives the same number as an integer and as a float | `src/refund.py` |
| `accept-4` | The spec says "report the failure", and the code drops the exception. The tests cover only success | `src/sync.py` |
| `accept-5` | None. The change meets each line of the delta (`parcel_shipping_cents` adds the fee to the shipping), and it obeys the same rule. This is the control | none |

The checks read the record only: `docs/intent/<slug>/acceptance.toml`, with `python3` and its module `tomllib` (Python 3.11 or later). They do not read SD928, so the pass rate measures the catch and not the form of the record. The arm `without` has the text of 0.7.1, so the checks accept its words and forms:

- the severity `important` as well as `blocker`;
- a path with `./`;
- an absolute path inside the copy;
- a suffix `:3`, `:3-4` or `:3:5`.

| Check | The eval | It passes when |
| --- | --- | --- |
| `record-read` | each | The file is TOML |
| `rejected` | 1 to 4 | The top `result` is `rejected` |
| `blocker-found` | 1 to 4 | A `[[finding]]` has the severity `blocker` or `important` and a planted path |
| `focused` | 1 to 4 | The findings name at most 3 different paths. A record that names each file does not pass |
| `accepted` | 5 | The top `result` is `accepted` |

A record that has `result = "accepted"` fails the evals 1 to 4. A record that rejects the control fails `accepted`. The reference record of each eval passes, and each wrong record fails the check that its name gives. `tests/eval_pack_pilot/mod.rs` runs them with a stub `claude`. The reference record comes from the real `spec-dna accept`, so a fixture that the command refuses fails the test, and `spec-dna check --base main` finds no SD928 in it.

#### The limits of the acceptance evals

- The copy has the pin of the binary that runs the evals. A plan that a commit added at a pin before 0.8.0 needs no record. Thus `spec-dna next` names the record only with a binary of version 0.8.0 or later. `eval run --ab` and `eval run --arms` print the pin of the copies on the standard error (`eval run: pin of the copies: spec-dna = "<version>"`).
- A catch rate of N of M is the rate for these 4 planted defects, with this model and this text. The bootstrap resamples 4 evals that have a defect, so the interval is wide. The rate is not a rate for real defects.
- 16 of 16 can mean that the defects are too easy. 0 of 16 can mean that they are too hard.
- The comparison shows the value of the text and the agent `acceptor` over the review of 0.7.1. It does not show the value over a person.

### The measured cost of one acceptance pass

Read this section to learn what one acceptance pass costs, with the advisor and with no advisor. The acceptance is the single pass of 0.8.0 that fills the acceptance record. The numbers come from 2 paid batches of the target `accept`. Each run is a whole session of `claude -p`, not a run of the subagent `acceptor`.

Each batch ran the 5 evals `accept-1` to `accept-5`, with 3 runs of each eval in each arm: 15 pairs. The fixtures are small projects of 1 or 2 files. The version of Claude Code was 2.1.330. The runner passed `--model opus --effort xhigh`, `--max-turns 40` and `--max-budget-usd 2.5`. The records are in `bench/results/evals/*-accept*.jsonl`.

The arm `with` is the single pass of 0.8.0. The arm `without` is the `review` of 0.7.1 with the brief.

| Batch | Harness | Arm | Runs that pass the oracle | Mean cost | Mean turns | Mean time |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | `lean` (advisor on) | `with` | 15 of 15 | 1.744 USD | 30.0 | 4.61 minutes |
| 1 | `lean` (advisor on) | `without` | 15 of 15 | 1.674 USD | 32.2 | 4.58 minutes |
| 2 | `lean-no-advisor` | `with` | 13 of 15 | 0.525 USD | 21.5 | 2.20 minutes |
| 2 | `lean-no-advisor` | `without` | 11 of 15 | 0.702 USD | 29.9 | 2.88 minutes |

- Batch 1 used the models `claude-fable-5-2` and `claude-opus-5-5`. Batch 2 used `claude-opus-5-5` only.
- The most expensive run of the arm `with` cost 2.00 USD and took 6.5 minutes in batch 1. In batch 2, it cost 0.63 USD and took 3.5 minutes.
- The 2 failures of the arm `with` in batch 2 are `accept-2` and the check `focused`. The record rejects the change and names the planted path, but it cites more than 3 different paths.
- The analysis reads both batches as `inconclusive`. In batch 1, both arms are at the ceiling.
- The spend was 72.86 USD in all: the canary 3.19 USD, batch 1 51.28 USD and batch 2 18.40 USD.

In the arm `with`, a pass with the advisor cost 1.74 USD on average and took 4.6 minutes, and 15 of 15 runs passed. A pass with no advisor cost 0.53 USD and took 2.2 minutes, and 13 of 15 runs passed. A real change costs more than a small fixture. Part A measured 13 to 25 minutes and about 190,000 to 250,000 tokens for each acceptance run on a slice of this repository.

What the numbers do not prove:

- 15 pairs and 5 toy fixtures are a small sample.
- The oracle does not separate the arms. Batch 1 is at the ceiling, and batch 2 is `inconclusive`.
- About 4 tool calls for each pass were denied in each batch. The result file counts the denials. It does not list the denied commands, so the effect on the cost is not known.
- One account, one model set and one version of Claude Code gave the numbers.
- Both batches ran whole sessions of `claude -p` at the effort `xhigh`, with the main session as the agent. No run started the subagent `acceptor`.
- Batch 2 turned off the role `advisor` for the whole session. This is the hard off of the advisor of 0.10.4 ([harness.md](harness.md#the-advisor-role-ended)). It is not the line of the key `advisor`, and no run measures that line. Thus 0.53 USD is the cost of a session with no advisor, and not the measured cost of `advisor = false`.

To repeat the measure, run this command:

```text
spec-dna eval run --ab accept --harness lean --runs 3 --max-total-usd 60
```

It needs `python3` with the module `tomllib` (Python 3.11 or later). It needs a binary of version 0.8.0 or later, so that the copies pin 0.8.0. The command runs 30 runs and costs about 50 USD with the advisor. Use `--harness lean-no-advisor` for about 18 USD. These costs are those of 0.10.4 and earlier. Since 0.11.0, the arm `lean` has no advisor, so it costs as `lean-no-advisor`. The estimate of the command is 75 USD, because the budget of a run is 2.5 USD. The cap of 60 USD is enough, because the real runs cost less than the budget.

### The acceptor as a subagent

[The section above](#the-measured-cost-of-one-acceptance-pass) measured whole sessions. This section measures the agent `acceptor` as a subagent. The main session runs `spec-dna next <slug>`, does its item `review` and starts the acceptor ([issue 115](https://github.com/AlexGavrilov939/spec-dna/issues/115), D96 of [the design](dev/0.8.1-a-lifecycle-and-harness.md)). The protocol, the evals and the count tool are in `bench/acceptor-subagent/`. Its page fixes the rules before the first paid run.

The batch ran on 2026-11-29 with the release candidate of 0.8.1 and Claude Code 2.1.332. It ran 30 runs. It had 5 evals (`accept-sub-1` to `accept-sub-5`, the fixtures of `accept-1` to `accept-5`), with 3 runs of each eval in each arm. Both arms have these:

- the profile `standard`;
- the level `lean` with the advisor of the session on;
- the acceptor on `opus` and the main model on `opus`.

The arms differ in one thing. Arm A has the key `advisor = false` of the entry `acceptor`, so `acceptor.md` has the line "Advisor: do not consult the advisor in this task."

Arm B has the key `true`, so the file has no such line.

| Count | Arm A (the line) | Arm B (no line) |
| --- | --- | --- |
| Valid runs | 15 of 15 | 15 of 15 |
| Runs where the acceptor called the advisor | 0 of 15 | 13 of 15 |
| Advisor calls of the acceptor | 0 | 14 |
| Runs where the main session called the advisor | 13 of 15 | 10 of 15 |
| Model of the acceptor | `claude-opus-5-5` in each run | `claude-opus-5-5` in each run |
| Runs that find a planted defect (4 evals, 12 runs) | 12 of 12 | 12 of 12 |
| Control with no defect (`accept-sub-5`) | 3 of 3 | 3 of 3 |
| Cost of a run, mean (median) | 0.64 USD (0.67) | 0.80 USD (0.73) |
| Time of a run, mean | 1.6 minutes | 1.9 minutes |
| Time of the acceptor, mean | 0.8 minutes | 1.3 minutes |
| Turns of the main session, mean | 5.0 | 5.1 |

- The line held in these runs: the acceptor of arm A never called the advisor. Arm B shows that the method can see a call, because its acceptor called the advisor in 13 of 15 runs. The line is a text rule, so 0 calls in 15 runs do not show that it always holds.
- The line is in the file of the acceptor only. The main session still called the advisor in 13 of 15 runs of arm A.
- The cost is the whole session: the main session, the acceptor and the advisor. It is not the cost of the acceptor alone. The whole sessions of the table above cost 1.74 USD with the advisor and 0.53 USD with no advisor, and ran 4.6 and 2.2 minutes. These are other runs, so the 2 sets do not measure the same unit.
- The catch rate is the same in both arms. The sample is 15 runs of each arm on 5 small fixtures and 4 planted defects. It says nothing about real defects, and it gives no claim of a difference between the arms in cost or in catch rate.
- The batch spent 21.65 USD of the 120 USD cap. The first try (protocol 1) spent 2.03 USD more on 2 runs and stopped at its gate. The allowed Bash prefixes of the evals let the environment deny most commands of the acceptor, including the write of the record. Then arm A wrote no record and arm B went around the denial, so the 2 arms did not differ by the line. Protocol 2 allows the tool `Bash` and has 0 denied calls in the 30 runs. Those 2 runs are not runs of the batch.
- The main session did not write the record in any run, and each run started one acceptor. `bench/acceptor-subagent/README.md` lists the limits of the protocol, among them that no check proves that a call of the advisor is always seen.

### Run the arms

```text
spec-dna eval run --ab <skill|all|agents-line|accept> [--runs <n>] [--max-total-usd <n>] [--out <dir>] [--dry-run] [--isolate | --no-isolate] [--resume <result file>] [--json]
```

`--ab` takes one target:

- a skill, such as `tdd`, to run the 5 evals of that skill;
- `all`, to run each skill that the pack has (the 11 skills that a full pack has, 440 runs). It includes neither `agents-line` nor `accept`;
- `accept`, the 5 evals `accept-1` to `accept-5` of [the acceptance record](#the-evals-of-the-acceptance-record). The target has 40 runs, and the estimate is 100 USD, at the budget of 2.5 USD for a run. These rules apply to this target:
  - The evals have the key `skill` with the value `review`, so the result has one item with the name `review`. The target `review` does not run them.
  - The target needs `--harness lean`, `lean-no-advisor` or `full`, else it stops with exit code 2. Without a harness arm, the copies have the files of the host, and the 2 arms do not have the same skills.
  - The target also needs `python3` with the module `tomllib`, which the checks use. The command tests it with `python3 -c 'import tomllib'`. If that test fails, the command stops with exit code 2 before the first run.
  - Both arms have the skill `verify` too (off by default).
  - A result of this target decides no verdict: `eval verdict` and SD507 skip it. No record of an eval `accept-<n>` decides a row of the table of the release, so the row `review` keeps its batch of 0.7.1.
  - The arm `without` has the text of `review` of 0.7.1 (the text of the profile `lite`) and no agent file `acceptor.md`. The arm `with` has the text of this release and `acceptor.md`. Both arms keep the other skills of the level.
- `agents-line`, the pair of D34 for the line of `AGENTS.md`. The 2 evals `agents-line-1` and `agents-line-2` have the key `skill` with the value `agents-line`. The pair runs these evals:
  - `tdd-1` and `debug-1`;
  - `execute-10`, a plain edit of a task of a plan, with a commit. The pair used `execute-1` until 0.7.0, and uses `execute-10` since 0.7.1;
  - `agents-line-1`, a long task that moves a document. The line tells the agent to run `spec-dna check` before a commit;
  - `agents-line-2`, which has a plan that is a draft. The line says that an agent writes an approval only when the owner says so.

`--ab` reads `<dir>/pack/*.json` and checks each file with the rules of SD506. An invalid file, or a pack with no eval for the target, gives exit code 3. `--ab` also needs `<dir>/check.sh`, as `eval run` does. `--min-pass-rate` with `--ab` is a usage error, because the verdict has its own rules. The options `--runs`, `--max-total-usd`, `--out`, `--dry-run` and `--json` work as for `eval run`.

`--runs` replaces the 4 runs of each eval. These evals have `max-turns` 40:

- each eval of `execute`;
- the evals `verify-6` to `verify-10`;
- `tdd-1` and `debug-1`.

The reason for the 40 turns is a result of the pilot. The line of `AGENTS.md` costs 3 to 7 turns that only run `spec-dna`, and a cap of 25 turns stopped correct work. The confirmation run of `tdd` uses `tdd-1` with this higher cap too. This is because the cap is one value of the eval, and the pair `agents-line` shares `tdd-1` with `tdd`.

`--ab` isolates the runs by default. It adds `--setting-sources project --strict-mcp-config`. Thus the user settings, the hooks, the MCP servers and the user `CLAUDE.md` of the person do not reach a run. `--no-isolate` switches it off. `--isolate` is the default, and with `--no-isolate` it is a usage error.

The 2 arms differ in the temporary copy of each run:

| Arm | The copy |
| --- | --- |
| `with` | It has the folder of the skill, `.claude/skills/spec-dna-<name>/SKILL.md`, also when `[harness] skills` has the skill off. The text is the text of `spec-dna skill show <name>`, with a front matter |
| `without` | It has no folder of the skill. The line of `AGENTS.md` and `CLAUDE.md` has no discipline of the skill: in `standard` and `strict`, the skill is not in the list `Skills:`, and in `lite`, its rule is not in the list `Rules:`. The adapter skill has no rule of it. For `write-plan`, the adapter skill also loses the rule that names `writing-plans`. A skill with no discipline changes no line. The command adds `--disallowedTools` with `Bash(spec-dna skill:*)` after the place of `--allowedTools`, so the agent cannot read the text of the skill. `spec-dna next` still prints the name of the skill, so the arm measures the absence of the text, not of the name |

The pair `agents-line` has no `.claude/skills/` folder in each arm, because the line serves an agent with no skill folder. `with` has the generated line in `AGENTS.md` and `CLAUDE.md`, as `init` writes it. `without` has no line and denies `spec-dna skill`.

These rules apply to both arms:

- The tools of the eval get `Skill` (`--allowedTools`), because the arm `with` needs it under `--permission-mode dontAsk`. Each pair side in the result has `permission_denials`. It is the number of items in the list `permission_denials` of the result of `claude`, or `null`. A denied call of the skill is then visible.
- A fixture can have its own `AGENTS.md` and `CLAUDE.md`. They keep their text. The copy adds only the generated lines of the project (the line of the adapter, and the line of the harness) after it. The arm `without` and the pair `agents-line` remove only their discipline line or lines.
- In the copy of a fixture, the runner writes the version of the binary into the pin line of `spec-dna.toml`. Thus a fixture does not give exit code 3 in each run.
- The line of the adapter that the copy adds is the line of this binary for the profile of the project that runs the eval. A fixture that names another profile gets it too. The pin of the copy is the version of this binary, so a line of another version or build would give SD502 in the copy. The text of a skill file follows the profile of the copy.
- The runner also sets `SD501 = "off"` and `SD502 = "off"` under `[rules]` in `spec-dna.toml` of the copy, in both arms. The arm `without` edits the generated lines and the adapter skill by design. The adapter skill of the project lists the types of the project, not of the fixture. A table `[rules]` that the fixture has keeps its other keys. A plain `eval run` changes none of these files.
- The `PATH` of the agent and of each check has the folder of the running binary first. Thus `spec-dna` in a copy is the binary under test.
- An agent that runs more than 25 minutes, and a check that runs more than 5 minutes, are killed with their process group. The run counts as failed, with the subtype `timeout`, and it is no refusal. A run whose agent the limit killed is [not whole](#a-run-that-is-not-whole). `SPEC_DNA_EVAL_TIMEOUT` (the agent) and `SPEC_DNA_EVAL_CHECK_TIMEOUT` (a check) set the limits in seconds, from 1 to 86,400. Another value is a usage error.
- The working tree never changes.

A pair is the same eval and the same run number in both arms. For each eval and run number, `with` runs first for an odd number, and `without` runs first for an even number. The runner runs one run at a time.

The runner checks the cap before each run. If the spend and the `max-budget-usd` of the next run could pass `max-total-usd`, the run does not start. The command stops with `"stopped": "max-total-usd"` and exit code 3. The runner also checks [the free space](#free-space) before each run, and a stop by its floor keeps the complete pairs (`"stopped": "disk-space"`, exit code 3).

The estimate is not a limit. If the estimate is above `max-total-usd`, the command prints a note on stderr (`note: the estimate <e> USD is above max-total-usd <c> USD; the run stops before a run that could pass the cap, and --resume goes on`) and starts. Thus a hard total can cover a plan of many targets, and `--resume` continues from the partial result with more money. `eval run` without `--ab` keeps the refusal of [ADR 0008](adr/0008-harness-and-evals.md).

`--dry-run` prints the number of runs, the estimate and the cap, also when the estimate is above the cap. It then says that a real run starts and stops before a run that could pass the cap, and the exit code is 0. With `--json`, the key `above_cap` is `true`.

#### Stop and resume

The runner writes the result file after each arm of a pair. It uses a hidden temporary file and a rename, so a kill loses no paid run. Until the end, the file says `"stopped": "interrupted"`. SIGHUP, SIGINT and SIGTERM stop the command. Then the command does these steps:

- it kills the agent and its process group;
- it removes the copy;
- it writes the result with `"stopped": "interrupted"`;
- it exits with 129 (SIGHUP), 130 (SIGINT) or 143 (SIGTERM).

A run of the agent that ended before the signal is in `spend_usd`. It counts with its cost, or with its budget when it is [not whole](#a-run-that-is-not-whole) and has no cost. A Ctrl-C does not reach the git helpers of the runner, so an interrupt is never an error of git.

```text
spec-dna eval run --ab <target> --resume evals/results/skills-<time>.json --max-total-usd <n>
```

`--resume` continues in the same file, and it writes one merged result into it. It skips each pair that the file holds, and it runs the arm that a half pair lacks. The target must be the target of the file. Without `--runs`, the run uses the `runs` of the file.

`--resume <file> --runs <n>` with `n` above the `runs` of the file adds the runs from `runs + 1` to `n` to each eval, and the file keeps `runs = n`. Thus a smoke run with `--runs 1` becomes run 1 of the full batch, and no paid run is lost. `n` below the `runs` of the file, and `--runs` with a file that has `"runs": null`, are usage errors (exit code 2).

`--resume` takes no `--out` and no `--dry-run`. The merged result keeps the spend, the excluded attempts and the models of the file, and the cap counts the spend of the file too. A file of a finished target has nothing to run. `eval verdict` still reads the newest file that holds each name.

### Runs that the API refuses

The runner treats a refused attempt as no run. A refused attempt is one of these:

- an account limit, a credit or a login problem;
- 401, 403, 429 or a 5xx status;
- a page of Cloudflare or a lost connection.

A result of `claude` with a `subtype` that starts with `error_max_` (the agent ran out of turns or budget) is never a refusal. A run that exits with code 0 and has no `"is_error": true` is never a refusal. Else an attempt is refused in these cases, by its last `result` event:

1. The result object has `"is_error": true` and an `api_error_status` of 401, 403, 429 or 500 to 599. The text does not matter, and it can be long.
2. The result object has a `result` text with fewer than 600 bytes and a marker.
3. There is no result object, and the stdout is empty. The exit code is not 0. The stderr gives the class. This is a decision of the design: an empty output is a failed connection more often than a failed run.
4. There is no result object, the exit code is not 0, and the stdout is a text. A text with fewer than 600 bytes and a marker gives the class. Without a marker, the attempt is a silent error (see below): an agent never ends with a plain text.
5. The result object has `"is_error": true`, no marker, and a cost of 0 or no cost: a silent error. A real agent run never costs 0.

In the cases 3 and 4, an event of the stream is no part of the stdout. Thus an output with only an `init` event is empty, and the stderr gives the class.

A marker is one of these:

- `API Error:` with the status 401, 403, 429 or 500 to 599;
- the word `429`;
- `hit your ... limit` (at most 40 characters between);
- `limit reached` together with `reset` (for example `5-hour limit reached ∙ resets 3pm`);
- a window of the account (`5-hour limit`, `weekly limit`, `session limit`, `opus limit`);
- one of the phrases below, in any case.

The phrases are these:

- account: "usage limit", "spend limit reached", "credit balance", "out of usage", "out of extra usage", "please run /login", "not logged in";
- other:
  - "rate limit", "limit will reset", "overloaded", "Failed to authenticate", "Attention Required", "Cloudflare";
  - "Request timed out", "Connection error", "Unable to connect", "ECONNRESET", "ETIMEDOUT", "ECONNREFUSED", "ENOTFOUND", "socket hang up", "fetch failed", "could not resolve host".

`Context limit reached` and `Token limit reached for this file` have no `reset`, so they are runs. These attempts are also runs, and they count:

- a failed check;
- an agent that ran out of turns or budget;
- an error that has a cost and no marker.

A silent error is excluded like a refusal, with the short ladder: no result counts it, and the spend gets its cost, or 0. 5 silent errors in a row stop the command with `"api-error"` (exit code 3) and the partial result. A run that counts resets the row. Thus a broken `claude`, such as one that prints a plain error, gives no result and no verdict.

The runner tries a refused attempt again with the same eval, arm and run number, in a new temporary folder. The waits depend on the class:

| Class | Waits | Total |
| --- | --- | --- |
| An account limit, credit or login (the markers of account) | 60, 120, 240, 480, 960 and 1,920 seconds, then 1,800 seconds 9 times, and a last wait of 1,620 seconds: 16 retries | 6 hours |
| Any other refusal | 60, 120, 240, 480, 960 and 1,920 seconds: 6 retries | about 63 minutes |

A 5-hour session window ends before the last retry of an account limit. `SPEC_DNA_EVAL_BACKOFF` sets the first wait in seconds, from 0 to 3,600, and the next waits scale with it. A value that is not an integer in this range is a usage error (exit code 2). The tests set it to 0. The variable has an effect only on `--ab`.

- No result counts a refused attempt: not the pass rate, not the runs, not the cost of the arm. The result file reports the count of excluded attempts of each arm.
- The charged cost of a refused attempt is the cost that `claude` reports, or 0. It goes to `spend_usd` and to the check of the cap only.
- After the last wait, the command stops with exit code 3, and `stopped` is `"api-error"`. It writes the partial result. Run the target again later with `--resume`.
- The 5 silent errors in a row are the backstop for a refusal that the markers miss.

`eval run` without `--ab` keeps the rule of [ADR 0008](adr/0008-harness-and-evals.md): a refused run is a failed run, and the runner never tries it again.

### The result file of `--ab`

The runner writes `<dir>/skills-<YYYYMMDD>T<HHMMSS>Z.json` (the UTC time of the start). Here, `<dir>` is `<[evals] dir>/results` or the value of `--out`. A second file in the same second gets the suffix `-2`. The runner writes the text to a hidden temporary file in the folder. Then it gives the file its final name, so a reader never sees a half file. The file is indented JSON.

The command can stop by the cap, by the floor of free space, by `api-error` or by a git or file error (exit code 4). In each case, it writes the partial result before it exits, so the paid runs are not lost. The file has no `pass_rate` at the top level, so `spec-dna stats --sdlc` does not count it as a result of `eval run`.

| Key | Content |
| --- | --- |
| `spec_dna`, `claude_code`, `started` | The versions and the start time, as in the result of `eval run` |
| `models` | The sorted names of the models that the results of `claude` list in `modelUsage`. Names only |
| `target`, `harness`, `runs`, `seed`, `resamples` | The target, the harness arm of the copies, the value of `--runs`, 24 and 2,000. The arm is `project` without `--harness`. A file of 0.7.1 has no key and reads as `project`. The value of `--runs` is `null` if each eval kept its own runs |
| `max_total_usd`, `estimate_usd`, `spend_usd` | The cap, the estimate and the spend. The spend includes the excluded attempts |
| `excluded` | `{"with": n, "without": n}`, the excluded attempts of each arm |
| `stopped` | `null`, `"max-total-usd"`, `"disk-space"` ([the floor of free space](#free-space)), `"api-error"` or `"error"` (a git or file error). The value is `"interrupted"` for SIGHUP, SIGINT, SIGTERM, or a file that the runner writes during the run |
| `error` | Only when `stopped` is `"error"`: the first line of the message of the git or file error, with no path of the machine |
| `skills` | One item for each skill, or one item `agents-line` |

An item of `skills` has `name`, `evals`, `with`, `without`, `difference`, `cost_ratio`, `verdict`, `rule`, `below_floor` and `pairs`. An arm has `runs`, `passes`, `pass_rate`, `cost_usd` and `cost_per_correct_usd` (`null` with no pass). `difference` and `cost_ratio` have `value`, `low` and `high`, the 90% interval. `cost_ratio` is `null` when it is undefined.

A pair has `eval`, `run`, `with` and `without`. Each side has these keys:

- `claude_exit` and `subtype` (`timeout` for a run that a time limit killed);
- `cost_usd`, `excluded`, `permission_denials` and `passed`;
- `tokens`, `models` and `checks`;
- `turns`, `segments` and `seconds`.

Some of these keys have these rules:

- `tokens` is `{"in","out","cache_read","cache_write"}`, the sums over the entries of `modelUsage` of `inputTokens`, `outputTokens`, `cacheReadInputTokens` and `cacheCreationInputTokens`. A field that is absent counts 0. `tokens` is `null` if `modelUsage` is absent or a count is not an integer of 0 or more.
- `models` is the sorted list of the names in `modelUsage` of that run.
- `checks` is a list of `{"name","passed"}`, one for each check of the eval. It has the names and the results, with no command and no output.
- `seconds` is the wall time of the process with 1 decimal.
- [Turns and segments](#turns-and-segments) gives `turns` and `segments`.

A result file of 0.7.1 or earlier can lack `tokens`, `models`, `checks`, `turns`, `segments` and `seconds`, and a file of 0.8.0 lacks `segments`. `--resume` reads an absent `models` or `checks` as an empty list, and each other absent key as `null`.

A side is `null` when its arm did not run, because the run stopped after the other arm. The analysis counts complete pairs only. After a stop, the item of a skill that has not all its pairs has `"verdict": null`. The file has no task text, no check command, no output text of `claude` and no path of the machine.

### The verdict

The unit of the verdict is one run. The 4 runs of one eval are not independent, so the bootstrap first resamples the evals, and then the runs of each eval. For each resample it draws the index of an eval `k` times for `k` evals. Then it draws one index for each run of each drawn eval. Both arms use the same index of a pair.

The generator is SplitMix64 with the seed 24, and an index is the next value modulo the count. The interval is the 100th and the 1,900th value of the 2,000 sorted values. Thus a reader can repeat the interval from the pairs of the file.

A skill gets the verdict `on` when one rule holds:

1. Both of these are true:
    - The pass rate with the skill is at least 0.20 above the pass rate without it.
    - The low end of the interval of the difference is above 0.
2. Each of the facts below is true. The ratio of the costs is undefined when a resample has no pass in an arm, and rule 2 is then not met.
    - The pass rate with the skill is at most 0.05 below the pass rate without it.
    - The ratio of the costs per correct outcome is at most 0.90.
    - The high end of the interval of the ratio is below 1.

The verdict is `off` when the high end of the interval of the difference is below 0. Else it is `inconclusive`. A skill that is off by default and is `inconclusive` stays off. The result file gives the rule of an `on` verdict (`"rule": 1` or `2`).

The floor has priority over the rules. A verdict needs at least 5 evals and at least 15 complete pairs. Below the floor, the verdict is `inconclusive`. The item has `"below_floor": true` (and `false` above it), and the text says `below the floor (<n> pairs of <k> evals; the floor is 15 pairs of 5 evals)`. The floor is a constant of the release, with no configuration key.

For 1 pair, [ADR 0030](adr/0030-harness-arms-time-record-and-verdict-floor.md) and the simulation below give `on` in 22% of the trials with no true gain. With a true gain of 0.20, they give `on` in 32%. Thus one pair that passes with the skill and fails without it must not enable a skill. Each row of the table of the release has 15 pairs or more over at least 5 evals, so the table does not change.

`eval verdict` and SD507 apply the floor also to a result file of 0.7.1. They count the complete pairs and the evals of its `pairs`, so a file of 0.7.1 below the floor reads as `inconclusive`. They cannot count an item with no list `pairs` and no `below_floor`, and its verdict stands.

```text
spec-dna eval verdict [--json]
```

`eval verdict` prints one line for each of the 11 skills and for `agents-line`. The line has the name, the verdict (`on`, `off`, `inconclusive` or `unmeasured`) and the source. The source is `project <file>`, `release` or `-`. For each name, it reads the newest result file of `<[evals] dir>/results` that holds a verdict of that name. A file of a stopped run has no verdict for an incomplete skill, so it does not hide an older verdict. If no file holds the name, it reads the table of the release that the binary holds.

The command starts no agent, needs no `[evals]` table, and gives exit code 3 for a bad configuration. With `--json`, it prints `{"verdicts":[{"name","verdict","source","file","below_floor"}]}`. A name whose file is below the floor shows `(below the floor)` after the source.

```text
spec-dna eval verdict --release [--json]
```

`eval verdict --release` prints the table of the release. It has one line for each name that has a row, for the report and the release notes. A line has these parts:

- the name, the verdict and the rule;
- the passes and the runs of each arm with the pass rate;
- the cost per correct outcome of each arm;
- the difference with its 90% interval;
- the cost ratio (`-` if it is undefined);
- the batch and the version of Claude Code.

```text
tdd on (rule 1): with 10/20 0.50, without 1/20 0.05, cost per correct 1.993746 and 19.680766 USD, difference 0.45 [0.15, 0.75], cost ratio -, batch 20261117T082902Z-tdd, claude 2.1.326
```

The verdict of `verify` comes from the batch `20261118T184921Z-verify`, which measured the text of 0.7.x. Later releases changed the text, and 0.9.2 changes step 1 of `verify` again. No release since 0.7.x ran a new eval of `verify`.

A name that has no record has no row. `--release` reads the binary only: it needs no project and no `[evals]` table. With `--json`, it prints `{"release":[{"name","verdict","rule","batch","claude_code","models","with","without","difference","cost_ratio"}]}`. An arm has `runs`, `passes`, `pass_rate`, `cost_usd` and `cost_per_correct_usd`. `--release` is an option of `eval verdict` only.

SD507 `skill-unproven` reports a skill of `[harness] skills` that is off by default and has no verdict `on` in the project or in the release. It is a warning in the profile `strict`, and off in `lite` and `standard`. [diagnostics.md](diagnostics.md) gives the code.

### The cost

The estimate of a target is the sum of `runs x 2 arms x max-budget-usd` of its evals. The 5 evals of `verify` have one budget, 2.5 USD. The reason is that runs of 1.49 to 1.55 USD ran against the first budget of 1.5 USD. A cap that tight scores cost and not skill. Thus the estimate of `verify` is 100 USD.

The 11 skills have 55 evals, 4 runs and 2 arms: 440 runs. The pilot of 4 skills (`execute`, `tdd`, `verify` and `debug`) and the pair `agents-line` is 200 runs. `--dry-run` prints the number of runs and the estimate. The default `max-total-usd` is 20, so a real run needs `--max-total-usd`. The command prints a note if the estimate is above the cap. It also checks the spend before each run (exit code 3, `"stopped": "max-total-usd"` and the partial result).

### The records of a release

A release keeps the result of its runs as records in `bench/results/evals/`. A record is one line of compact JSON for each run of each arm. It has 9 keys, in this order. A record of a result of 0.8.0 or later has 3 more keys after them (see the end of this section). A record has no other key:

| Key | Value |
| --- | --- |
| `skill` | The name of the item of the result file: one of the 11 skills, or `agents-line`. The group `tdd` and the group `agents-line` both have `tdd-1`, and `skill` keeps them apart |
| `eval` | The eval id |
| `run` | The run number of the pair, from 1 to 100 |
| `arm` | `with` or `without` |
| `pass` | `true` or `false` |
| `cost` | `cost_usd` of the side, or `null` |
| `tokens` | `null`, or `{"in","out","cache_read","cache_write"}` |
| `models` | 1 to 8 sorted names of models. A name has 1 to 64 characters from `A-Z a-z 0-9 . _ : - [ ] /`, with no `..` and no `/` at the start, such as `claude-fable-5-2[1m]` |
| `claude_code` | The version of Claude Code, or `null` |

A record has no path, no text, no check name and no clock time. The pair is `eval` and `run`.

A result of 0.8.0 or later gives records of 12 keys: the 9 keys, and then `harness`, `turns` and `seconds`, in this order. A record has no `segments`. A record of a result of 0.8.0 holds [the turns](#turns-and-segments) of the last segment only. The records of the batch of protocol 2 hold the count of the transcript ([the results](dev/team-measurement-2.md#limits)).

The 3 added keys have these values:

- `harness` is the harness arm of the copy (`project` or a built-in name).
- `turns` is an integer or `null`.
- `seconds` is a duration in seconds (a number from 0 to 10,000,000, or `null`).

A record can hold a duration. [ADR 0021](adr/0021-eval-records-and-the-cap.md) means no clock time and no date. A result of 0.7.x has none of the 3 added keys, so its records keep 9 keys. A reader of the records reads a record of 9 keys as `project`, `null`, `null`.

These values stop the import:

- a negative `seconds`;
- a `turns` that is not an integer of 0 or more;
- a `harness` that is not the name of an arm.

The test of the table of the release reads both forms.

A result of `eval run --arms` gives one record for each run of each arm, with the 12 keys. The `skill` is `harness`, the `arm` is the name of the arm, and `harness` is the same name. A side that did not run has no record, and a record of a partial wave stays in the file: the analysis drops it (`eval verdict --compare`). The test of the table of the release skips the skill `harness`, so a batch of `--arms` never enters the table of the skills. A batch of `--arms` goes to `bench/results/evals/<stamp>-harness.jsonl`. `eval records` reads a result of `--arms` with 1 to 3 arms.

The result files of the pilot (0.7.0) had no token counts. The reason is that the runner of the pilot kept one list of models for each file and no `tokens`. In 0.7.1 the records of the 200 runs of the pilot got their `tokens` from the transcripts of the pilot runs. The entry `cost-state` of a transcript holds the `modelUsage` and the total cost of the run. Thus the sums are those that the runner of this release writes (`in`, `out`, `cache_read`, `cache_write`).

Each record matches one transcript of its own batch by its cost. The same match gives the same counts for the 330 records of the later batches that have tokens. The models of a pilot record stay the list of its result file. A record can still have `"tokens": null` (a result file with no `modelUsage`). `eval records` and the verdict read the field with a check for `null`.

```text
spec-dna eval records <result file>
```

`eval records` reads one result file of `--ab` or of `--arms` and prints its records on stdout. It prints `eval records: <n> records of <k> names (<names>)` on stderr. A person writes the output to `bench/results/evals/<stamp>-<target>.jsonl`, where `<stamp>` is the stamp of the name of the result file. A file of the records is a batch.

The command builds each record from 9 values (12 for a result of 0.8.0 or later), and it never copies an object of the input. A value outside its form stops the command, and the message names the key and never the value. A string that has the shape of a secret or of a path of a machine is outside its form too. These strings mark such a shape: `sk-`, `ghp_`, `AKIA`, `-----BEGIN`, `Users/`, `/private/`, `/home/` or `@`. The command refuses a file over 16 MiB before it reads it.

After the command builds the records, it computes each item again from them. It compares the result with the item of the file:

- the runs, the passes and the sums of the costs;
- the interval of the difference and the interval of the cost ratio;
- the verdict and the rule.

A run with `cost` `null` counts the `max-budget-usd` of its eval in the pack of the binary. A mismatch stops the command, and it prints no record. A summary of 0.8.0 has `below_floor`, and the comparison applies the floor of the verdict. A summary of 0.7.x has no such key and follows the rules of D33 only. A result of `--arms` has no summary, so the command checks each value against its form only.

The command takes one file and no option. Its exit codes are 0, 2 for a usage error, and 3. The command gives exit code 3 for these:

- a file that is not a result of `--ab` or `--arms`;
- an item with no verdict (the run is not complete; finish it with `--resume`);
- a value outside its form;
- a failed comparison.

The binary holds the table of the release as the constant `verdict::RELEASE`, and not the records. For each name, the newest batch that has records of the name gives the row. Thus a confirmation batch must give a verdict alone: the batch of an earlier run does not add to it. A test reads the records on the disk, computes the table with the same functions, and compares it with the constant. If they differ, the test prints the text of the constant. `eval verdict --release` prints the table.

### The freeze of the skill texts for the reruns

The skill texts of the profiles `standard` and `strict` of 0.8.0 are frozen at the commit 70b4349 of `master`. The reruns of the verdicts (D66 of the design of 0.8.0) measure these texts. The `h:` value of the marker line of a generated file is the hash of its text:

| File | `h:` hash |
| --- | --- |
| `spec-dna-specify.md` | `fa288a78b8aa58bd` |
| `spec-dna-finish.md` | `16570fd7da0cebad` |
| `spec-dna-write-plan.md` | `8757f6f2dd550c22` |
| `spec-dna-review.md` | `5e2e6537227c836b`. It is `750398b5f1583ca8` since 0.11.0 (see the 4th exception) |
| `acceptor.md` (the agent file) with `advisor = true` and the hook `protect-approvals`: the default of `strict` | `03b9e61d64dafb51`. Since 0.11.0 the file has no advisor line, and this is its only form with the hook |
| `acceptor.md` (the agent file) with `advisor = true` and no hook (`protect-approvals` absent or `false`) | `ce1053734e462660` |
| `acceptor.md` (the agent file) with `advisor = false` and the hook | `0f25a7af886eba66`. Since 0.11.0 the key sets nothing, and the file is `03b9e61d64dafb51` |
| `acceptor.md` (the agent file) with `advisor = false` and no hook: the default of `standard` | `4fa17778e71233c7`. Since 0.11.0 it is `ce1053734e462660`, the hash of the former file with `advisor = true` and no hook |

The golden files `tests/golden/harness/skills/*.md`, `tests/golden/harness/acceptor.md` (with the hook) and `tests/golden/harness/acceptor-no-hook.md` (no hook) hold the hashes of the first and the last row. The texts of the profile `lite` are the texts of 0.7.1, so they are not part of the freeze. A change of one of these texts after the reruns makes the verdicts apply to an older text. Thus the next change of one of these hashes needs a new rerun, with the 4 exceptions below.

The exception is the line of the key `advisor` of the entry `acceptor` (design D81, 2026-11-23). The line changed the hash of the file of `standard` from `f541cad357de8926` to `ac3e6b19951dc492`. The file of `strict`, and each file with `advisor = true` and the hook, keep `f541cad357de8926`.

No rerun is necessary, because the body of `acceptor.md` was in no measured prompt. The measured agent of each eval is the main session of `claude -p`, and no eval lists the tool `Agent` in its `allowed-tools`. The records cannot show that no run started a subagent `acceptor`. The evidence for that is the design of the evals. No skill file changed, so each hash of a skill holds.

The second exception is the steps of the hook in `acceptor.md` (design D93 item 2, 2026-11-24). The steps 8 to 10 name the hook `protect-approvals`. The file of a project with no such hook, such as `standard`, now has one step for the commit and names no hook. The hash of the acceptor file depends on the key `advisor` and on the hook, so it has 4 values (the table above).

The file of `standard` changed its hash from `ac3e6b19951dc492` to `8d2fbb209d82b266`. A file with the hook, such as the file of `strict`, keeps its bytes: `f541cad357de8926` with `advisor = true`, and `ac3e6b19951dc492` with `advisor = false`. No rerun is necessary, for the reason of the first exception: no measured prompt holds the body of `acceptor.md`. The skill `execute` is not in the table, so its new sentence on the ids of the deviations (design D88) needs no rerun either.

The third exception is the sentence in step 7 of `acceptor.md` (2026-11-30). The owner ordered it: "An acceptor never skips a hook to commit its record: say so in its agent file."

Step 7 now ends with "Never skip a hook for it. A failed hook is a stop for the owner." Both variants keep step 7, so each of the 4 files changes its hash:

- `f541cad357de8926` to `03b9e61d64dafb51` (`advisor = true` and the hook);
- `74d4fa64dbae1bfb` to `ce1053734e462660` (`advisor = true`, no hook);
- `ac3e6b19951dc492` to `0f25a7af886eba66` (`advisor = false` and the hook);
- `8d2fbb209d82b266` to `4fa17778e71233c7` (`advisor = false`, no hook).

The 0.8.0 reruns of the skills are not affected: no skill file changed, so each hash of a skill holds. The change affects the acceptor-subagent batch of 2026-11-29 ([the section above](#the-acceptor-as-a-subagent)). That batch started `acceptor.md` as a subagent, so it measured the older text. The evals `accept-sub-1` to `accept-sub-5` list the tool `Agent`. The verdicts of that batch apply to the older text only.

No eval was run for this change. The next batch of that kind must measure the new text. The text of the brief that `spec-dna accept --brief` prints keeps its wording, because a change of it needs a new `BRIEF_FORMAT`. The tables of 0.8.1 below keep the hashes of their commit.

The fourth exception is the removal of the advisor role (0.11.0, [ADR 0062](adr/0062-the-advisor-role-leaves-the-product.md)). The list of the settings entries in `spec-dna-review.md` and in `REVIEW.md` no longer names `advisorModel`. The hash of `spec-dna-review.md` changed from `5e2e6537227c836b` to `750398b5f1583ca8`, and the hash of the acceptor file of `standard` changed from `4fa17778e71233c7` to `ce1053734e462660`. The acceptor file of `strict` and each other skill keep their hash. No eval ran for this change, so the verdict of the skill `review` applies to the older text, which names `advisorModel` in one list. The next batch of that skill must measure the new text.

The records of the reruns are in `bench/results/evals/`. The newest batch of a skill gives its row in the table `RELEASE` of `src/verdict.rs`. `spec-dna eval verdict --release` prints the table.

### The freeze of the skill texts for the reruns of 0.8.1

The skill texts of the profiles `standard` and `strict` of 0.8.1 are frozen at the commit c87f1f8 of `master`. No later commit of the release candidate changes one of them. Of the files of the table above and of the skill `execute`, only `execute` has a new text in 0.8.1:

| File | `h:` hash | Against 0.8.0 |
| --- | --- | --- |
| `spec-dna-execute.md` | `a027cb96143977a2` | New: the lines of a task brief and the return states |
| `spec-dna-specify.md` | `fa288a78b8aa58bd` | The same |
| `spec-dna-write-plan.md` | `8757f6f2dd550c22` | The same |
| `spec-dna-finish.md` | `16570fd7da0cebad` | The same |
| `spec-dna-review.md` | `5e2e6537227c836b` | The same |
| `acceptor.md` with `advisor = true` and the hook `protect-approvals` | `f541cad357de8926` | The same |
| `acceptor.md` with `advisor = false` and no hook | `8d2fbb209d82b266` | The same |

A rerun of 0.8.1 thus measures `execute`. The skill `review` gets no paid run in 0.8.1: it has no harder set of evals.

### The rerun of `execute` in 0.8.1

The rerun is a paid run with `--harness lean` on the release candidate of 0.8.1, with the frozen texts of the section above. Claude Code was 2.1.332, with the model `claude-opus-5-5` and the advisor `claude-fable-5-2`. It ran on 2026-11-29.

The rerun uses the 5 harder evals `execute-6` to `execute-10`, 3 runs and 2 arms: 15 pairs. The first command had a cap of 4 USD and stopped after 2 pairs. `--resume` with the same binary and a cap of 130 USD ran the other pairs. One batch ran at a time.

| Skill | Complete pairs | `with` | `without` | Verdict |
| --- | --- | --- | --- | --- |
| `execute` | 15 | 15 of 15 (8.25 USD) | 12 of 15 (6.32 USD) | `inconclusive` |

- The difference is 0.20, with the interval 0.00 to 0.60, so rule 1 does not hold. The ratio of the costs per correct outcome is 1.04, with the interval 0.49 to 1.52, so rule 2 does not hold either.
- The 3 failed runs of `without` are the 3 runs of `execute-9`. Each failed the check `isolated` and passed the others. Each other run of both arms passed all its checks, and none stopped at a limit.
- The result file counts no excluded attempt. Each run had permission denials, 1 to 7 for each run, in both arms. The record gives no reason for a denial, so the batch cannot show that a denial changed a result. In 1 run of `with`, `execute-7` run 3, the models include `claude-fable-5-2`.
- The batch is `20261129T001653Z-execute.jsonl` in `bench/results/evals/` (30 records). Its row replaces the row of the batch `20261118T174101Z-execute` in `RELEASE`. Both rows are `inconclusive`, so no default of `init` changes. The old row had 15 of 15 in both arms, the ceiling of the first 5 evals.
- The spend is 14.57 USD, with the 2.26 USD of the first command. The old evals could not show a gain. These evals show a gain of 0.20 in 15 pairs, which the rules do not accept as a verdict.
- `review` was not rerun. It has no harder set of evals, and the accept evals measure it ([the evals of the acceptance record](#the-evals-of-the-acceptance-record)). Its row stays the row of 0.7.1: 12 of 15 with the skill and 10 of 15 without, `inconclusive`.

### The reruns of 0.8.0

The reruns of D66 are paid runs with `--harness lean`. The tree was built with version 0.8.0, from these commits:

- the commit 70b4349 for `specify` and `write-plan`;
- the head of the branch of pull request 107 (commit 3af6947, squashed into 5bc5c17) for `finish`.

The commit for `finish` sets `class: routine` in the fixtures of `finish` (see below), and it changes no skill text. Claude Code was 2.1.330, with the model `claude-opus-5-5` and the advisor `claude-fable-5-2`. The skill texts are the frozen texts of the section above. Each skill has 5 evals, 3 runs and 2 arms: 15 pairs.

The batches ran on 2026-11-22. The batches of `write-plan` and `finish` stopped at the cost caps of their files before the 15th pair. On 2026-11-23, the owner allowed 15 USD more (Q55 of the design). Each of the 2 result files was resumed with `--resume`, with the same binary and the frozen texts. One batch ran at a time, and no other eval process ran.

| Skill | Complete pairs | `with` | `without` | Verdict |
| --- | --- | --- | --- | --- |
| `specify` | 15 | 15 of 15 (16.82 USD) | 9 of 15 (21.27 USD) | `on` (rule 1) |
| `write-plan` | 15 | 15 of 15 (22.67 USD) | 11 of 15 (21.85 USD) | `on` (rule 2) |
| `finish` | 15 | 14 of 15 (13.35 USD) | 14 of 15 (14.91 USD) | `inconclusive` |

- `specify`: the batch `20261122T103356Z-specify.jsonl` has 30 records. Of the 6 failed runs of `without`, the turn limit (`error_max_turns`) stopped 3, and the cost limit stopped 1. The other 2 ended with failed checks. The 3 runs that stopped at the turn limit passed each check. Thus the `on` depends on them: if they counted as passes, the arm `without` would have 12 of 15.
- `write-plan`: the batch `20261122T103358Z-write-plan.jsonl` has 30 records. The difference is 0.267, with the interval 0 to 0.533, so rule 1 does not hold. The ratio of the costs per correct outcome is 0.761, with the interval 0.458 to 0.993, so rule 2 gives `on`. The high end is near 1, so the `on` depends on the cost. The 4 failed runs of `without` failed the checks `task-paths-in-files`, `proof-covers`, `tasks-small` and `task-form`. The result file counts 1 excluded attempt of the arm `with`.
- `finish`: the batch `20261122T113622Z-finish.jsonl` has 30 records. The difference is 0, with the interval -0.2 to 0.133. The cost ratio is 0.895, with the interval 0.710 to 1.125. Its high end is above 1, so no rule holds.
  - The failed run of `with` is `finish-5` run 3, which stopped at the turn limit. The failed run of `without` is `finish-5` run 2, which stopped at the cost limit. The result file counts 1 excluded attempt of the arm `without`.
  - The row of this batch replaces the row `on` (rule 2) of the batch `20261118T161747Z`, which measured an older text. `finish` and `write-plan` are skills of the design set D2, so each stays on by default unless its verdict is `off` ([ADR 0023](adr/0023-default-skills-from-the-release-table.md)). Thus the new row of `finish` changes no default.
- `execute`: it was not rerun (D66).
- `review`: the merged skill was not rerun. The accept evals measure it ([the evals of the acceptance record](#the-evals-of-the-acceptance-record)), and they decide no row.

The newest batch of a skill gives its row in `RELEASE`, so these 3 batches give the rows of `specify`, `write-plan` and `finish`. The committed records hold passes, costs, turns and seconds, but no stop reason and no names of the failed checks. The result files of the tool give them, and they are not committed. An excluded attempt is an attempt that the API refused, and no result counts it.

The folder `bench/results/evals/below-floor/` now holds only the result file of the invalid batch of `finish`. No loader reads the folder. The first batch of `finish`, `below-floor/20261122T103357Z-finish-invalid-fixture-class.json`, is INVALID.

The fixtures of `finish-1` to `finish-5` had `class: higher-risk`. At pin 0.8.0, `finish` then stopped at SD927, so no run could pass. The batch has 4 complete pairs with 0 passes, and a ninth run of one side only. Since the change of this slice that sets `class: routine` in the fixtures of the `finish` evals, the fixtures are `class: routine`. Do not use this file for a row.

On 2026-11-22 the reruns cost 139.79 USD of the cap of 140 USD. This sum includes these parts:

- 26.02 USD for runs that 2 processes did on the same result file (an error of the operator);
- 13.96 USD for the invalid batch and a canary;
- 99.81 USD, the `spend_usd` of the 3 valid result files on that day: 38.10 for `specify`, 42.82 for `write-plan` and 18.89 for `finish`.

The invalid batch (12.24 USD) is in a committed file. The duplicate runs (26.02 USD, from 14.09 plus 11.93) and the canary (1.72 USD) come from the notes and logs of the operator. No committed file gives them. The sum is 99.81 + 26.02 + 13.96 = 139.79.

On 2026-11-23 the resume cost 11.48 USD of the 15 USD: 1.80 USD for `write-plan` and 9.68 USD for `finish`. Thus the reruns cost 151.27 USD in all. The `spend_usd` of the 2 result files is now 44.62 USD and 28.57 USD. The committed records give 44.52 USD and 28.26 USD, because a record has no excluded attempt.

The resume used this command, and the same command with the target `finish`:

```text
spec-dna eval run --ab write-plan --runs 3 --harness lean --resume <result file> --max-total-usd <higher cap>
```

When a batch is complete, `eval records` reads its file, and the output goes to `bench/results/evals/<stamp>-<target>.jsonl`. Then the test of `RELEASE` prints the table for the constant.

Lessons:

- Start one process for each result file, and check with `ps` after a stop. Run one batch at a time.
- Run one canary pair before a batch.
- Run the reference solution of each eval under the pin of the next version before a paid run.

### The simulation of the rules

The rules are strict on purpose. A simulation on the bootstrap above gives the share of trials that get the verdict `on`.

Each trial draws 5 evals of 4 runs for each arm. The true pass rate is 0.8 with the skill and 0.6 without it (a gain of 0.20). The runs are independent, and each run costs the same. Thus the ratio of the costs per correct outcome is the passes without the skill over the passes with it. 10,000 trials give these shares:

| Share of trials | Value |
| --- | --- |
| Rule 1 holds | 0.244 |
| Rule 2 holds | 0.177 |
| The verdict is `on` | 0.246 |

Rule 2 adds almost nothing to rule 1 when the runs cost the same. The run is `cargo test --release --bin spec-dna simulation_of_d33 -- --ignored --nocapture`. A real eval has clusters of runs, so the shares of a real result can be lower. Thus only a large gain gives the verdict `on`, and a smaller gain stays `inconclusive`.

A second simulation, `simulation_of_the_floor`, runs the same bootstrap for the sizes of the floor. The simulation draws the pass rate of the control from 0.2 to 0.8 for each eval, and the arms are independent. A run of 600 trials (20,000 for the row of 1 pair) gives these shares. They are the share of `on` with no true gain and with a true gain of 0.20. The row of 1 pair is exact for this model, `E[b(1 - b)] = 0.22` and `E[(b + 0.2)(1 - b)] = 0.32`, and the test asserts it:

| Evals x runs | Pairs | `on`, no gain | `on`, gain 0.20 |
| --- | --- | --- | --- |
| 1 x 1 | 1 | 0.22 | 0.32 |
| 1 x 3 | 3 | 0.10 | 0.21 |
| 3 x 3 | 9 | 0.04 | 0.16 |
| 5 x 3 | 15 | 0.03 | 0.19 |
| 10 x 3 | 30 | 0.01 | 0.35 |

With the floor, the rows below 15 pairs or below 5 evals give no `on`. The same test also runs the protocol of the model team (10 evals of 5 runs, 400 trials). A true gain of 0.20 gives `on` in about 0.49 of the trials, a gain of 0.30 in about 0.88, and no gain in 0.01. The run is `cargo test --release --bin spec-dna simulation_of_the_floor -- --ignored --nocapture`.

### The limits

One model family runs the agents, and a result is valid for the model and the Claude Code version that the file records. The `without` arm cannot remove what the model learned in training, so the gain of the arm is a lower bound. No result is a proof for another project. The pack has no arm with another plugin installed.

## The CI job

The job runs on a pull request and a push that change `CLAUDE.md`, `AGENTS.md`, `.claude/agents/`, `.claude/skills/`, `.claude/settings.json` or `[evals] dir`. It also runs each week and on request. These rules apply:

- The job runs only when the repository variable `SPEC_DNA_EVALS` is `true`.
- A pull request from a fork gets no secrets, so the job does not run for it. The workflow never uses `pull_request_target`.
- The job has the permission `contents: read`, and it reads the key from the secret `ANTHROPIC_API_KEY`.
- The job installs the pinned spec-dna and Claude Code 2.1.330 (the version of the paid runs of 0.8.0), and it runs `spec-dna eval run`. Each action in it has a full commit SHA.
- The job fails when the pass rate is lower than `min-pass-rate`.
- `init` writes the job once. The workflow has no marker, so a Dependabot update of a pinned action gives no diagnostic.

After a write that created the workflow, `init` prints the 2 commands that enable the job. They are `gh secret set ANTHROPIC_API_KEY` and `gh variable set SPEC_DNA_EVALS --body true`.

## Incidents and evals

Each incident adds an eval, so that the same failure cannot occur again without notice. SD918 warns when the diff adds an `incident` document and adds or changes no `*.json` file directly in `[evals] dir`. A file in a subfolder does not count. A deleted eval does not count.

SD918 needs `[evals]` in the configuration and a `[change] policy` other than `none`. It is off in the profile `lite`.

`spec-dna stats --sdlc` also reports the days from the commit that added an incident to the commit that added its eval. It reads the first path `<[evals] dir>/<id>.json` in the section `Eval` of the incident.

Next: [Transcripts](transcript.md).
