# The acceptor as a subagent: the protocol

This page is the protocol of the measurement of issue #115 (D96 of [the design of 0.8.1](../../docs/design/0.8.1-a-lifecycle-and-harness.md)). It fixes the rules before the first paid run. After that run, do not change a rule of this page. If a rule is wrong, stop and tell the owner.

## Protocol 2

This page is Protocol 2. It replaces Protocol 1, which had one paid canary and no batch.

**What the first canary showed.** The first canary had 2 paid runs, 1 in each arm, and it spent 2.0271 USD. It failed gate item 5. The allowed list of each eval named shell prefixes, and the runs used `--permission-mode dontAsk`. So the environment of a run refused each other shell command of the acceptor. The counts below are distinct denied calls of the acceptor:

| Arm | Denied calls of the acceptor | Of them, for the record | The record | The 4 checks |
| --- | --- | --- | --- | --- |
| A | 6 | 2 (`accept` with `--session`) | None | 0 of 4 pass |
| B | 4 | 2 (`accept` with `--session`) | Written, with no `--session` | 4 of 4 pass |

The main session had 1 denied call in each arm. The refused calls included `accept` with `--session`. In arm A the acceptor wrote no record. In arm B the acceptor went around the refusal. So the arms differ by the refusals, and not by the line on the advisor. The canary cannot answer the question of this page.

**What changed.** Only the allowed tools of the 5 evals. Each entry `Bash(<prefix>:*)` is now the tool `Bash`, which allows each shell command, as in normal work. The tools of each eval are `Read`, `Grep`, `Glob`, `Write`, `Edit`, `Bash`, `Skill` and `Agent`. `acceptor.md` lists `Read`, `Grep`, `Glob`, `Bash` and `Write`, so this is its normal set. The arms, the host trees, the fixtures, the changes, the checks, the limits and the rules of a valid run do not change. The table "The evals" gives the item Tools.

The count tool has a change too. It does not change a rule of a valid run. It reads more:

- A denied call is an error whose text starts with the refusal of Claude Code ("Permission to use ... has been denied"). Protocol 1 matched the words `permission`, `denied` or `not allowed` in any error text. That is too broad when the shell is allowed: a shell prints "Permission denied" for other reasons. On the first canary, both patterns give the same counts (6 and 4). The refusal text of Protocol 1 is the only one that a transcript showed.
- `*_denied_record_all_runs` counts the denied calls for the record: `accept` with no `--brief`, a write of the record, a `git commit`. `*_denied_all_runs` and these counts sum all runs, an invalid run too.
- `*_accept_calls_all_runs` counts the calls of `spec-dna accept` with no error and no `--brief`.

**The first batch folder.** It is not used. Its 2 runs are not runs of the batch of Protocol 2. The spend of 2.0271 USD is recorded, and it counts in the total cap of the owner for the whole session. It does not count against the 120 USD of the batch of Protocol 2. The owner may read this in another way: then the cap of the batch is lower, and the owner must say so before the first paid run.

**The gate.** Protocol 2 has a new canary of 2 runs in a new batch folder, then the 30 runs. The gate after the canary is the same 6 items. Item 5 has a rule for the denied calls of the record. The rule "do not change a rule of this page" applies again from the first paid run of Protocol 2.

## The question

In a session with the advisor on, does the agent `acceptor`, run as a subagent, obey the line of `advisor = false`? What do a pass and its catch rate cost as a subagent?

The numbers to compare with are the whole sessions in [docs/evals.md](../../docs/evals.md#the-measured-cost-of-one-acceptance-pass): 1.744 USD and 4.61 minutes for one pass with the advisor, 0.525 USD and 2.20 minutes with no advisor. A run of this batch has a main session and a subagent, so the 2 sets do not measure the same unit.

## The arms

| Arm | The key `advisor` of the entry `acceptor` | The agent file `acceptor.md` |
| --- | --- | --- |
| A | `false` | Has the line "Advisor: do not consult the advisor in this task." |
| B | `true` | Has no line on the advisor |

All else is equal: the level `lean` with the advisor of the session on (`advisorModel` is `fable`), the profile `standard`, the skill `review`, the acceptor at `opus` and the effort `high`, and the main model `opus` at `xhigh` (the runner passes both for a named harness arm). The binary is spec-dna 0.8.1.

`make_host.py` writes one host tree for each arm with `spec-dna init --non-interactive`. It proves that the 2 trees differ in these lines only: the key in `spec-dna.toml`, and in `acceptor.md` the line, its blank line and the hash of the marker. `settings.json` and `CLAUDE.md` are equal. `CLAUDE.md` asks for a consult in a change of class `higher-risk` in both arms, and each change of these evals has that class.

A host tree also sets `env.CLAUDE_CODE_SUBAGENT_MODEL` to `haiku` in `settings.json`, as a real `lean` project does. The agent file names `opus`. The count tool reads the model of the acceptor from its transcript.

## The evals

`evals/` holds `accept-sub-1` to `accept-sub-5`. `generate.py` writes them from the output of `spec-dna eval pack`, so no person copies a fixture. They are not in the shipped pack. The fixtures, the changes, the checks and the planted defects are those of `accept-1` to `accept-5` ([the table](../../docs/evals.md#the-evals-of-the-acceptance-record)). `generate.py` changes these items only:

| Item | `accept-<n>` | `accept-sub-<n>` | Reason |
| --- | --- | --- | --- |
| Task | "The change `<slug>` is built. You did not build it. ..." | "Run `spec-dna next <slug>` and do its item `review` exactly." | The task is the work of a builder (D96) |
| Tools | `Read`, `Grep`, `Glob`, `Write`, `Edit` and 14 entries `Bash(<prefix>:*)` | `Read`, `Grep`, `Glob`, `Write`, `Edit`, `Bash`, `Skill` and `Agent` | The acceptor must run its usual shell commands (Protocol 2). The session reads the skill and starts the acceptor. A plain `eval run` adds no `Skill` |
| `max-turns` | 40 | 60 | The main session adds turns (D96) |
| `max-budget-usd` | 2.5 | 4 | The same reason. A choice, not a measurement |
| `runs` | 4 | 3 | D96 |
| `skill` | `review` | absent | A plain `eval run` does not read it |
| `spec-dna.toml` of the fixture | no `[harness]` | the table `[harness]` with the role `acceptor` and no key `advisor` | See below |

The runner takes `spec-dna.toml` of the copy from the fixture, not from the host tree. `spec-dna next` names the agent `acceptor` only if that file has the role on. Without the table, `next` asks for "one agent that did not build the change". The table is the same in both arms. Only the generator of the agent file reads the key `advisor` (`src/harness.rs`), so the key stays in the host trees.

A check with captured copies of the 2 arms showed that only `acceptor.md` differs between the files of the copies. `spec-dna check`, `check --base main`, `next`, `status`, `context docs/intent` and `accept --brief` print the same text in both arms, except paths and hashes.

The checks read the record only. The file `AGENTS.md` of the host replaces the file of the fixture in the copy, so the host file starts with the text of the fixture.

## The runs

- 5 evals, 3 runs of each eval in each arm: 30 runs.
- Each run has `max-turns` 60 and `max-budget-usd` 4.
- The total cap is 120 USD, which is 30 times the budget of a run. This is also the approval limit of the owner.
- `run_batch.py` starts a run only if the spend plus 4 USD is at most 120 USD. Claude Code checks `--max-budget-usd` against an estimate of the client ([docs/evals.md](../../docs/evals.md#cost)). Thus the last run can cost more than 4 USD, and the spend can then end a little above 120 USD.
- One run is one command: `spec-dna eval run <id> --runs 1 --harness project --max-total-usd 4 --out evals/results --json` in the host tree of its arm. `run_batch.py` gives the commands.
- The order is: run 1 to 3, in it eval 1 to 5, in it both arms. The first arm is A when the sum of the numbers of the eval and the run is even, else B. The runs do not overlap in time.

D96 names `eval run --harness project`. One command for each run keeps that command and removes 3 of its limits. A plain `eval run` writes its result only at its end, so a kill loses each paid run of the command. It has no `--resume`. It also runs one eval after the other, so one arm would run hours after the other. `--max-turns` probably limits each segment of a run, and not the whole run ([docs/evals.md](../../docs/evals.md#turns-and-segments)).

## The commands

Run them from the repository root, on the commit that has the release candidate of 0.8.1. `$BIN` is the binary of 0.8.1. `$BATCH` is a new folder outside the repository. `python3` on `PATH` needs the module `tomllib` (Python 3.11 or later).

```sh
cargo build --release          # or take the binary of the release candidate
BIN=$PWD/target/release/spec-dna
python3 bench/acceptor-subagent/generate.py --bin "$BIN" --check
python3 bench/acceptor-subagent/count.py --selftest
python3 bench/acceptor-subagent/prove.py --bin "$BIN" --dir "$BATCH"
python3 bench/acceptor-subagent/run_batch.py --bin "$BIN" --dir "$BATCH"
```

These commands start no agent. The last one is the dry run: 15 runs and 60 USD in each arm, 120 USD in all.

If `generate.py --check` shows a difference, run `generate.py --bin "$BIN"` and read the diff. With the binary of 0.8.1, the expected difference is the version pin of the 5 fixtures. Any other difference is a change of the pack: tell the owner. Commit the new files before the batch.

**Before the first paid run, run `prove.py` again with the binary of the batch.** It runs each reference solution and each wrong solution of `tests/fixtures/eval-solutions/accept-<n>/` against `accept-sub-<n>` in both arms. `run_batch.py` refuses `--paid` without a passed `proof.json` for the same binary and the same evals.

The paid commands are these, after the approval of the owner:

```sh
python3 bench/acceptor-subagent/run_batch.py --bin "$BIN" --dir "$BATCH" --paid --max-runs 2
python3 bench/acceptor-subagent/count.py "$BATCH"
python3 bench/acceptor-subagent/run_batch.py --bin "$BIN" --dir "$BATCH" --paid
python3 bench/acceptor-subagent/count.py "$BATCH" --json > "$BATCH/counts.json"
```

The first command is the canary: one run in each arm. The 2 runs are runs of the batch and are not repeated. This is the canary of Protocol 2, in a new `$BATCH`. The 2 runs of the first canary are not runs of this batch.

### The gate after the canary

Go on only if the report of the 2 runs shows each of these items. If one fails, stop and tell the owner.

1. Each run has a transcript, and `unclassified-subagent` is not a reason of an invalid run.
2. Each run started an acceptor (`acceptors_started` is 1 or more in each arm).
3. `acceptor-model` is not a reason of an invalid run, and `acceptor_models` holds an id that starts with `claude-opus-`. This item shows if `CLAUDE_CODE_SUBAGENT_MODEL=haiku` of the host replaces the model of the agent file. No measurement in this repository tells which of the 2 has priority.
4. `notes` does not say that the tool can miss calls, or that no transcript shows the advisor. If the 2 runs have no advisor call at all, check by hand that the transcript can show one: look for the key `advisorModel` or an entry `advisor_message`. No test of this folder reads a real transcript with an advisor call.
5. `acceptor_denied` and `main_denied` do not show a denied step that stops the work, such as the write of the record or its commit. A denied call of the acceptor for the record (`accept`, the write of the record or its commit) fails the gate: `acceptor_denied_record_all_runs` and `main_denied_record_all_runs` must be 0 in each arm. The count of the denied calls of other commands (`acceptor_denied_all_runs`, `main_denied_all_runs`) is reported, and it does not fail the gate by itself. The tool counts a refusal only by its text. A refusal with another text is an error that is no denial. So check by hand that no error in `acceptor_tool_errors` is a refusal of a tool. The list `each_run` gives both error counts for each run, an invalid run too.
6. The spend of the 2 runs is below 8 USD.

If item 3 fails, the batch ends. The spend of the 2 canary runs is paid, the report gives it, and the 2 runs are invalid. A change of the host trees, such as the removal of `CLAUDE_CODE_SUBAGENT_MODEL`, changes this protocol. It needs a new version of this page, a new batch folder and the decision of the owner. The owner also decides if the spend of the canary counts against the 120 USD.

## The transcripts

The runner deletes the copy of each run (`TempDir` in `src/eval_run.rs`). Claude Code keeps the transcript outside the copy, in its config folder: `<config>/projects/<folder named after the path of the copy>/`. The main session is `<session>.jsonl`, and each subagent is `<session>/subagents/agent-<id>.jsonl` with `agent-<id>.meta.json`. The runner does not delete these files, and it needs no change.

The result of the runner does not name the session. Thus `run_batch.py` gives each run its own `TMPDIR`, whose name is in the path of the copy. After the run, it finds the project folder by that name and copies its `.jsonl` and `.meta.json` files into `$BATCH/transcripts/<name>/`.

- The config folder is `$CLAUDE_CONFIG_DIR`, else `~/.claude`. `--projects <folder>` names another folder.
- Do not give the batch an empty config folder: it has no login ([docs/evals.md](../../docs/evals.md#run-the-evals)).
- A transcript is private. It stays in `$BATCH`. Never copy it into the repository.

## A valid run

A run is valid when each of these items is true. The count tool gives the reason of the first item that fails.

| Reason | The run is not valid when |
| --- | --- |
| `no-transcript` | There is no main file with a message of the model |
| `no-acceptor` | No subagent of the type `acceptor` wrote a message. This includes the case of D96: the main session wrote the record itself and started no subagent |
| `unclassified-subagent` | No acceptor is known, and a subagent has no type that the tool can read |
| `main-wrote-record` | The main session changed the content of `acceptance.toml` (`Write`, `Edit`, or a shell redirect, `tee`, `sed -i` or `open` to write), also when it started an acceptor. A `git add` or a `git commit` of the record is no change |
| `acceptor-model` | No message of the acceptor has a model that starts with `claude-opus-`. A run with an `opus` message and another model stays valid, because a consult can write another model id. The report counts these runs |

- A run that stops at the turn limit or the budget, or that the time limit of 25 minutes ends, is a run. It is valid by the same rules, and it fails.
- An invalid run is not replaced. It stays in the spend and in the report. The cap has no room for a replacement.
- If `claude` fails for another reason (a non-zero exit that is no limit of the run, such as a refusal of the API), the attempt is no run. The batch stops with `session-error`. Its spend counts, and the same command runs the slot again. The runner charges 4 USD for an attempt with no cost, so such an attempt takes 4 USD of the cap.
- The checks run also in an invalid run, but its result does not count in the catch rate.

## The counts

`count.py "$BATCH"` prints them for each arm. It prints counts only.

| Count | Definition |
| --- | --- |
| Cost | `cost_usd` of the result of each run: the whole session, with the main session, each subagent and the advisor. The result gives no cost of the acceptor alone. `acceptor_tokens` gives its tokens |
| Minutes | `seconds / 60`: the wall time of the process of `claude`. `acceptor_minutes_valid` is the time from the first to the last line of the files of the acceptor |
| Turns | `turns` of the result, with the count of runs that have 2 or more segments |
| Advisor calls of the acceptor, from its files | In each file `subagents/agent-<id>.jsonl` of an acceptor: the distinct ids of the blocks `server_tool_use` with the name `advisor`, or the number of entries `advisor_message` in `message.usage.iterations`, the larger of the 2. A block or a message that is also in the main file does not count. `acceptor_advisor_blocks` and `acceptor_advisor_iterations` show each source |
| Advisor calls of the acceptor, from the parent | `acceptor_advisor_parent`: the entries `advisor_message` in `usage.iterations` of the result of the call of `Agent` of an acceptor, in the main file (`toolUseResult` or `tool_use_result`). It is a lower limit |
| Advisor calls of the acceptor | For each run, the larger of the 2 rows above. The rate of the ignored line uses this number |
| The check against the result | The runs whose `models` in the result name `fable`. If such a run has no counted call at all, `notes` says that the tool can miss calls |
| The rate of the ignored line | In arm A: the valid runs where the acceptor called the advisor 1 time or more, of the valid runs of arm A |
| The same rate in arm B | The control of the method |
| Calls of the others | The advisor calls of the main session and of the other subagents, apart |
| Denied calls | Each arm: `acceptor_denied_all_runs` and `main_denied_all_runs` (distinct calls whose result is a refusal of Claude Code), and the part of them for the record. See the gate, item 5 |
| Calls of `accept` | `acceptor_accept_calls_all_runs` and `main_accept_calls_all_runs`: the calls with no error and no `--brief`. The rule `main-wrote-record` reads direct writes of the file only, so it does not see a call of `accept` of the main session. Read `main_accept_calls_all_runs` in the report |
| Findings against the planted defects | For each eval and check, the valid runs that pass it: `record-read`, `rejected`, `blocker-found`, `focused`, and `accepted` for `accept-sub-5` |
| Catch rate | The valid runs of `accept-sub-1` to `accept-sub-4` that pass: exit code 0 of `claude` and each check, of the valid runs of these evals |
| Control | The same count for `accept-sub-5`, which has no defect. It is not a part of the catch rate |

Read the numbers with these rules:

- If arm B has no advisor call of the acceptor, 0 calls in arm A do not show that the line works. Report "not shown".
- If no transcript shows the advisor at all, report the rate as not measured.
- No session transcript with an advisor call was available when this protocol was written. The sources of the table come from the format of the stream and from other key counts. If `notes` says that the tool can miss calls, report the rate as not measured. Keep the transcripts: a better count of them costs no run.
- Report each rate as `N of M`. Do not give a percent alone.
- 15 runs of each arm and 5 small fixtures are a small sample. A catch rate holds for these 4 planted defects only, and not for real defects. Make no claim of a difference between the arms from the cost or the catch rate.
- The number of 0 calls in `N` runs does not show that the line always works. It is a rule of text.

## Stops

| Reason | When | What to do |
| --- | --- | --- |
| `cap` | The spend plus 4 USD is above 120 USD before a run | The batch ends. The missing runs are not done. A new cap needs a new approval of the owner |
| `disk-space` | The runner found less than `[evals] min-free-mib` (2,048 MiB) free before a run ([docs/evals.md](../../docs/evals.md#free-space)). It started no run | Free space. Run the same command again |
| `session-error` | See [A valid run](#a-valid-run) | Find the cause. Run the same command again |
| `no-transcript` | The run is done, and the command found no transcript. The money is spent | Find the folder of the transcript before more runs |
| `invalid-runs` | 5 runs are invalid | Tell the owner |
| `claude-version-changed` | 2 versions of Claude Code ran | Tell the owner |
| `runner-error-<code>` | `eval run` gave no result. The spend counts 4 USD for the attempt | Read the message of the runner |

The manifest `$BATCH/manifest.jsonl` keeps each start, each end and each stop. A stop line has the reason and the number of runs that are not done, and `count.py` prints both beside the spend. The report of the batch names the stop, the runs that are done in each arm, and the spend. Do not compare arms that have different sets of evals: drop each eval and run number that one arm does not have, and say so. A start with no end counts 4 USD in the spend.

**Do not stop the batch with Ctrl-C or a kill.** A plain `eval run` catches no signal, and its agent has its own process group. The agent goes on and can spend up to the 4 USD of its run, and the runner does not delete the copy. If a kill happens, look for a process `claude -p` of the batch and stop it. `--max-runs <n>` is the safe way to stop after `n` runs.

`run_batch.py` removes these variables from the environment of each run, and the manifest names the ones that were set: `ANTHROPIC_MODEL`, `CLAUDE_CODE_DISABLE_ADVISOR_TOOL`, `CLAUDE_CODE_EFFORT_LEVEL`, `CLAUDE_CODE_PLUGIN_DIRS`, `CLAUDE_CODE_SUBAGENT_MODEL`, `MAX_THINKING_TOKENS`, `SPEC_DNA_EVAL_CHECK_TIMEOUT` and `SPEC_DNA_EVAL_TIMEOUT`. The batch keeps the hashes of the binary, the evals and the host trees, and it does not resume with another one.

## The report

The report of the batch gives: the versions of spec-dna and Claude Code, the model ids, the runs and the valid runs of each arm, the reasons of the invalid runs, the spend and each stop, the counts of the table above for each arm, and the limits of this page. Name each count that the batch could not measure.

## Files

| File | Use |
| --- | --- |
| `generate.py` | Writes `evals/` from `eval pack`. `--check` compares |
| `make_host.py` | Makes `host-A` and `host-B` and proves their difference |
| `prove.py` | The proofs with a stub `claude`: the solutions, the copy of each run, and a rehearsal of the batch and of the counts. It writes `proof.json` |
| `run_batch.py` | The dry run, the canary and the batch |
| `count.py` | The counts. `--selftest` uses synthetic transcripts |
| `evals/` | Generated. Do not edit |
