---
status: accepted
---

# 0061. A configuration change with its generated files

Status: accepted under the owner's word of 2026-12-30.

## Context and Problem Statement

The owner wants one pull request to hold a change of `spec-dna.toml` and the files that `init` and `upgrade` write from it, and nothing else. 3 facts of 0.10.4 come from a run on a synthetic tree:

1. SD503 accepts a file of the diff by its path (`init::is_tool_file`) and reads no byte of it. A pull request that sets a role model, the profile and the level, and commits the regenerated files, gives no SD503. A hand edit of such a file gives none either. A file that is no generated file gives SD503.
2. `init --reconfigure` renders `spec-dna.toml` again from the answers. Each comment of the old file is lost.
3. SD502 reports most disagreements between the configuration and a generated file. It does not report an entry of `.claude/settings.json` that the configuration no longer writes. With `helper = { claude-code = "none" }`, the key `env.CLAUDE_CODE_SUBAGENT_MODEL` stays, also after `init --reconfigure`. With `subagent-card = false`, the hook entry stays until `init --reconfigure`. `check` says nothing in both cases.

## Decision Outcome

Decision: SD503 reads the bytes of a generated file and compares them with a run of `init --reconfigure`. `init --reconfigure` edits `spec-dna.toml` in place. A new code, SD509, reports the stale entries of `.claude/settings.json`.

### The rule of SD503

The exceptions of ADR 0013 and ADR 0019 stay and come first. For each other path of the diff, SD503 uses 3 classes:

1. A file that `init` writes from an answer (the 2 hook files, a name that starts with `spec-dna`, the starter files of the evals): the path rule of 0.10.4. No configuration key gives these files, so no run can give them.
2. A file that `init` or `upgrade` writes for the adapters and the harness: it does not count if its head state equals its state in the run. A head state is its bytes or its absence, so a deleted file and a moved file are in the rule.
3. Each other path counts.

A generated file that the run writes and the diff does not hold gives no SD503. The head tree then has a file that disagrees with the configuration, and SD502, SD504 or SD509 report it.

### The run

The run is a process of the same binary: `init --reconfigure --non-interactive`. The working directory is a scratch copy of the tracked files of the base commit (`git clone --shared`, then a checkout of the commit) under the temporary folder of the system. The `spec-dna.toml` of the head replaces the file of the copy. The copy is removed after the run, and nothing is written in the repository.

The run uses the code path of `init --reconfigure`, so `check` and `init` cannot disagree on what a configuration generates. `upgrade` runs the same plan with the mode `Reconfigure`. A pull request of `upgrade` therefore gives the same files.

The run reads the tracked files of the base and the head `spec-dna.toml`. The email of git changes only `spec-dna.toml` (the answer for `approvers` of a new file), and SD503 reads no byte of that file in the run. An untracked file of the working tree is not in the copy, so the verdict is the same on each machine.

If the run gives no result, SD503 reads the paths as in 0.10.4 and the message says why. The cases are a head pin that is not the version of the binary (`init` refuses it), a `spec-dna.toml` that does not parse, an exit code of `init` that is not 0, and a base commit that git cannot read.

### The edits of `init --reconfigure`

`init` renders the new text as before. It then reads the old text and the new text as tables and compares them key by key. It applies the edits of `config_text` (`set_value`, `insert_keys`, `delete_key`, `delete_table`) to the old text. It reads the result and requires that it gives the table of the new text. If an edit refuses, or the table differs, `init` writes the new text as in 0.10.4, and the preview says that the comments are lost. A new table goes at the end of the file, as a table with a header. No dependency is new.

### SD509

SD509 `generated-disagrees-with-config` is a warning in `standard` and `strict`, off in `lite` (ADR 0003), and in no group. It covers 2 cases of `.claude/settings.json`: a handler `spec-dna hook <name>` for a hook that the configuration turns off, and `env.CLAUDE_CODE_SUBAGENT_MODEL` when the role `helper` has no model. The base comparison is the one of SD502.

### Limits

- A hand edit of a generated file in a pull request with `spec-dna.toml` gave no SD503 in 0.10.4. It gives SD503 now. The owner chose this rule.
- A hook file, a CI file and a starter file of the evals keep the path rule. A hand edit of them passes.
- The key of `settings.json` has no marker, so SD509 cannot tell a key of a person from a stale key. A person who sets `CLAUDE_CODE_SUBAGENT_MODEL` by hand, with `helper = none`, gets the warning. The rule `SD509 = "off"` turns it off. `init --reconfigure` removes a hook entry, and it does not remove this key: a person deletes it.
- The copy of the base needs a checkout of all tracked files. A pull request that holds `spec-dna.toml` and a generated file takes the time of one checkout. A repository with many files takes longer. Other pull requests start no run.
- SD509 does not read `modelSettings`, `permissions.deny` or `fallbackModel`: a person can set them for another reason.
- The edits keep the comments of the keys that stay. A comment above a key that goes stays in the file.

### Consequences

- Good: a configuration change and its generated files go in one pull request, and a hand edit of them does not.
- Good: `init --reconfigure` on an unchanged file writes no byte.
- Bad: SD503 starts a process and a checkout for a pull request that holds a generated file.
- Neutral: the list of paths in `docs/diagnostics.md` stays, because the run needs it to sort the paths and the fallback reads it.

## Amendments

### 2026-12-30

Runs on synthetic trees gave 4 more cases:

- If the pin of the head differs from the pin of the base, the change is an upgrade. SD503 reads the paths as in 0.10.4, and the message says why. The result of `upgrade` is not always a fixed point of `init --reconfigure`: on the fixture of 0.6.1 with the profile `strict`, `init --reconfigure` adds keys that `upgrade` does not write (for example `approval`).
- The run gets the harness of the base as its old harness, through the variable `SPEC_DNA_OLD_CONFIG` of its process. Without it, a move to the level `none` leaves the hook entries in `.claude/settings.json`.
- A copy in `.agents/skills/` that the head removes does not count when the base sets `agents-skills = true` (rule 19 of that change).
- `init` without `--reconfigure` can write other files. SD503 compares with `init --reconfigure` only.
