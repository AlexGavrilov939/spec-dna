# Transcripts: `spec-dna transcript`

This page lets you count what a coding agent used, with `spec-dna transcript`, which reads its session files. It reports, for each session and each episode, the token usage, the tool calls and the documents that the agent read. Use it to measure what an agent setup costs, or to compare 2 arms of an experiment with real usage instead of document sizes. With `--cost`, it reports the list price in USD instead ([Cost](#cost)).

An adapter reads the format of one agent ([Adapters](#adapters)). The examples read Claude Code sessions:

```sh
spec-dna transcript ~/.claude/projects/<project>/<session>.jsonl
spec-dna transcript <dir> --expect requirements/valves/closing --expect ADR-12 --json
```

An argument is a file or a directory. A directory gives every `.jsonl` file below it, so the command also reads the files of subagents. In a directory, a file that no adapter reads (for example a workflow journal) gives a warning, and the command continues. A file that you name must be a transcript. The command reads a file once, even if 2 arguments give it.

Run the command in a repository with `spec-dna.toml`. Then the report maps file reads to document ids and sections. Outside such a repository, the report has token and tool counts, and the ids in spec-dna output only.

## Privacy

A transcript can contain secrets: prompts, commands, file contents and tool output. The command prints counts, tool names, model names, times, session and agent ids, and spec-dna document and section ids. It never prints prompt, command, path or file text. It reads that text in memory to find document reads, and then discards it. With `--cost`, it also reads the branch and the paths that the edit tools name, to tie a session to a change ([Changes](#changes)). It prints none of them. A test with secret text in every field checks this rule.

The names and ids that the command prints come from the transcript. Each one must match a strict pattern, or the command prints `<redacted>` instead:

| Field | Pattern |
| --- | --- |
| Session id | A UUID in lowercase hexadecimal |
| Agent id | `main`, `sidechain`, or 1 to 32 lowercase hexadecimal digits |
| Origin | 1 to 32 lowercase ASCII letters and hyphens |
| Model name | 1 to 64 lowercase ASCII letters, digits and `.`, `-`, `_`, `:`, `@`, with a letter first |
| Tool name | 1 to 64 ASCII letters, digits, `_` and `-`, with a letter first (the tool name pattern of the Anthropic API) |
| Role, in the cost report | The pattern of a tool name |

Thus a malformed or hostile transcript cannot put free text into the report.

The cost report keeps the same rule. It prints USD values, counts, model names, roles, change slugs, the names of the 4 classes and the word `unassigned`. A slug prints only if it names a change of the repository ([Changes](#changes)). Else the change is `unassigned`. A model name that does not match its pattern has no price, and it prints as `<redacted>`, also in `unpriced`. A test with secret text in each field that the cost report reads checks this rule.

## Terms

| Term | Meaning |
| --- | --- |
| Session | All records with the same session id, from all files. The main agent and its subagents are in one session. |
| Agent | `main`, or the id of a subagent. |
| Episode | The records of one agent from one prompt to the next prompt of that agent. A prompt is a message that is not a tool result, not a meta message and not a compaction summary. Its origin is `human`, or the kind that the transcript records, such as `task-notification`. The report omits an episode without requests and without tool calls. |
| Request | One model request. A transcript can repeat the usage of a request on several lines. The file of a forked subagent can repeat records of its parent. The command reads the files of main agents first. It counts each request, prompt, tool call and tool result once, by its id. A message that the agent writes itself (`<synthetic>`) is not a request. |

## Metrics

| Metric | Source | Kind |
| --- | --- | --- |
| `tokens.input`, `cache_creation`, `cache_read`, `output` | The usage record of each request | Measured |
| `requests`, `tool_calls`, `tools`, `errors` | Tool calls and their results | Measured |
| `searches` | Search tools, and shell commands that start with `grep`, `rg`, `find`, `ag` or `fd` (not after a `\|`) | Measured for tools, heuristic for shell commands |
| `spec_dna_commands` | Shell runs of spec-dna, by subcommand: `init`, `check`, `context`, `show`, `mv`, `transcript`, `outline`, `help`, `version`. Any other word counts as `other` | Measured |
| `documents`, `doc_reads`, `repeated_reads` | See "Document reads" | Measured for read tools and spec-dna output, heuristic for shell commands |
| `spec_chars` | Characters of the tool results that the report gives to documents | Measured for read tools. Estimated for a shell result that names more than one document (the command divides the size evenly) |
| `spec_tokens_estimated` | `ceil(spec_chars / 4)` | Estimated. The same estimator applies to every arm. |
| `duration_ms` | First and last record time of the episode | Measured |
| `expected` (with `--expect`) | `read`: the expected documents that the agent read (a read of the front matter only does not count). `first_relevant_ms`: the time from the start to the first such read | Measured |
| `document_edits` | Edit and write tools on document paths | Measured |

The usage of a request includes the full prompt prefix, so `cache_read` grows with the length of a session. Thus `spec_tokens_estimated` is an estimate of the document text that entered the context. This estimate is not a share of the billed input.

## Document reads

The report gives a tool result to a document in these cases:

1. A file read tool reads a document path. If the read has a line range, the report lists the sections that the range overlaps. A range that covers only the front matter shows as `front matter only`. A read without a range is a full read.
2. A shell command gives a document path to a reader program, for example `sed -n 1,40p docs/a.md`. The reader programs are `cat`, `head`, `tail`, `sed`, `less`, `more`, `bat`, `nl`, `awk`, `grep`, `egrep`, `rg`, `ag`, `cut` and `diff`. The report counts a full read. A `>` target, `git add` or `wc` is not a read. If the command names several documents, each gets an equal share of the result size.
3. A shell command runs `spec-dna`, and its result contains section headers (`<!-- <id> h:<hash> ... -->`). Each served section counts. A listed stub does not count. In a repository with `spec-dna.toml`, only ids that name a document count. Elsewhere, only strings with the form of an id count (letters, digits, `-`, `_`, `.`, `/`, `#`). Thus other text with the same shape cannot reach the report.

A path maps to a document in this order:

1. the path relative to the repository root
2. the path relative to the working directory of the agent (a relative path starts there)
3. the longest tail of the path that has at least 2 segments and is a document path

Thus a session in an exported copy of the repository maps to the same ids.

## Cost

With `--cost`, the command prints the list price of the transcripts in USD, by change, model and role. It uses the same adapters, the same count of each request by its id and the same privacy rule. It prints this report instead of the read report. [commands.md](commands.md#transcript) gives the options and the exit codes.

```sh
spec-dna transcript <dir> --cost
spec-dna transcript <dir> --cost --change sensor-timeout --prices prices.toml --json
```

Give the folder of a session, so that the command also reads the files of the subagents. Run the command in the repository of the project. There it reads the changes and the advisor model.

### Prices

The binary has a price table with one row for each model id that the harness gives a role alias. A row gives the USD for 1 million tokens of input, output, a 5-minute cache write, a 1-hour cache write and a cache read. The rows come from the [price page of Anthropic](https://platform.claude.com/docs/en/about-claude/pricing), as it was on 2026-11-25. The page shows no date of its own. [src/prices.rs](../src/prices.rs) holds the rows, and the first line of the report names their date. A model with no row has no price.

`--prices <file>` reads a TOML file with one table for each model id. Each of its rows replaces the row of that model, and the other rows of the binary still apply. Quote a model id that has a `.`, a `:` or an `@`. The top key `date` is optional, with the form `YYYY-MM-DD`. It must be a day of the calendar. A table needs all 5 keys, and each value is from 0 to 1,000,000. Another key is an error.

```toml
# USD for 1 million tokens. These values are an example, not prices.
date = "2026-01-31"

[model-x]
input = 1.0
output = 5.0
cache-write-5m = 1.25
cache-write-1h = 2.0
cache-read = 0.1
```

### Count

The command counts each request once, by its id. A later usage of a request replaces the earlier one, unless it has fewer output tokens.

| Part | Price |
| --- | --- |
| Input, output and cache read of a request | The rates of the model of the request, in the role of its agent |
| Cache writes with a split | Each part at its own rate |
| Cache writes with no split, or in neither part of a split | The 5-minute rate. The report has the mark `estimated` |
| An advisor entry: the advisor tokens that the transcript records | The rates of the model of the entry, with the split of the entry, in the role `advisor`. It is 1 more request in the row of that model |
| A call of the advisor with no entry | A lower limit: the input, cache read and cache write tokens of the context before the first call, at the input rate of the advisor model |

The advisor calls of a session are the larger of 2 counts: its distinct advisor blocks and its advisor entries. A block that has no entry on its own request pairs with an entry that has no block on its own request, so a block and its entry on 2 requests are 1 call. The entry is the call, so the call is in the change of the request of the entry, and in the class of that change ([Advisor calls by class](#advisor-calls-by-class)). The block adds no call and no lower limit, also if its request is in another change. A request with 1 block and 1 entry is 1 call. A session with 2 blocks and no entry gets 2 times the lower limit. If blocks have no entry, the blocks with the largest context pair first, so the lower limit that stays is the smallest. The advisor model of the lower limit is the model that 0.10.4 used: the entry `advisor` of `[harness.roles]`, or `fable` when the table has no such entry. The price does not depend on the warning SD508, so it stays the same when you remove the entry ([harness.md](harness.md#the-advisor-role-ended)). There is no such model with no `[harness]` table, at the level `none`, with the entry `none` or `inherit`, or with a value that has no model id, such as `opus[1m]`.

### Roles

The role of a request of the main agent is `main`. The role of a request of a subagent is the type of that subagent. If its record names no type, the command takes the first type that a record of the same agent names, else `subagent`. The cost of the advisor has the role `advisor`. A subagent type with the name `advisor` shares that row, but it has no effect on `usd_lower_limit`.

### Changes

The command ties each episode to a change. It tries the rules in the order 1, 2, 4, 5, 6 and then 3, and the first rule that gives a change applies:

1. `--change <slug>` puts each session on that change.
2. The episode names the change. The first such name counts: a slug in a `spec-dna new intent`, `next`, `accept`, `approve` or `finish` command, or an edit below `<intent folder>/<slug>/`.
3. A record of a change has the session as an acceptor entry (`accept --session`) or as a follow-up entry (`accept --follow-up --session`). If 2 changes have it, the command takes the first change folder by name, else the first archive file. The rule applies only to an episode that no other rule ties. It does not apply to an episode that starts before the first episode with a change by rule 2 or rule 4. An episode of that kind that no other rule ties is `unassigned`. The start times decide: an episode that starts at the same time as that episode is not before it, and the order of the files of the input has no effect. An episode with no timestamp counts as the last one. So an episode with no timestamp is never before that episode, and if the first such episode has no timestamp, each episode with a timestamp is before it and is `unassigned`. If no episode has a change by rule 2 or rule 4, the rule applies to each episode that no other rule ties, as in 0.8.1.
4. The branch. A record of the episode names the branch of the agent (the key `gitBranch` of Claude Code). The branch gives a change when a segment of it is the name of a change. A `/` ends a segment, and the last such segment counts. Thus `feat/sensor-timeout` gives `sensor-timeout`, and `sensor-timeout-2` gives no change. If the episode names more than 1 branch, the first branch that gives a change counts.
5. The paths. The edit tools of the episode name files. The command takes each file as a path from the repository root, or from the working directory of the agent. It compares the paths with the `Files` of the plan of each started change, with the matcher of SD913. A started change has an `accepted` intent and a plan. The change with the most matching files counts. An equal number gives no change, also for a file that the plans of 2 changes match, because then the paths do not decide. A path outside the repository matches no plan. The command reads the plans as they are in the working tree.
6. The episode gets the change of the episode before it in the same agent. The first episode of a subagent gets the change of the main agent at its start. A later episode of a subagent gets it too, when the episode before it has no change. Thus a checker that a person resumes after the main agent names change A is in A, if its earlier episode has no change. If its earlier episode has a change, the resumed episode keeps that change.

Episodes that start at the same time have no order in time. Among them, an episode with a change by rule 1, 2, 4 or 5 comes first, and then the order of the names of the changes decides. So an episode that names nothing and starts with an episode that names change A is in A, and the order of the files of the input has no effect. Inside one file, a request goes to the episode that is open at its line.

Rule 6 comes before rule 3, for a main agent and for a subagent. A subagent shell has the session id of its parent, so the record of an acceptor names the whole session of the parent, and rule 3 first would put each episode of the session in the change of that record. An episode with no change by rule 2, 4 or 5 takes the change of the episode before it first. Thus an episode that names nothing, after an episode that names change A, stays in A. A verifier of change A that starts there stays in A too, also if the session has the acceptor of change B.

A follow-up entry has `agent` `unknown`, as each entry of a record has ([accept](commands.md#accept)): no tool gives a subagent its agent id. So the command ties a follow-up entry by its `session` only, as it ties an acceptor entry.

In 0.8.1, rule 3 came before rules 4 and 5 and applied to each episode. Now it comes last. An episode that names a change, or that has a branch or paths that tie it, keeps that change. A session that has a record can get other figures, also when it has names: the work before its first name is `unassigned`, an episode that names nothing takes the change of the episode before it, and a subagent takes the change of its parent. A session that has no record keeps its figures, except for the advisor calls ([Count](#count)), an episode with no timestamp (it counts as the last one) and episodes that start at the same time (the rule above gives them an order) and a subagent episode whose earlier episode has no change (rule 6). Thus the cost can move between changes, and between a change and `unassigned`, when you run 0.8.2 on a transcript that 0.8.1 priced. The command never gives a session to a change only because the repository has one started change. A session that no rule ties is `unassigned`, and the text output shows `unassigned` in place of a slug. `unassigned` is no name of a change, so `--change unassigned` is a usage error. For the same reason, `new intent`, `new spec` and `new plan` refuse the slug `unassigned`. A folder with that name that a person made by hand is no change for this report, so the sessions on it are `unassigned`.

A name is a change only in 3 cases:

- It is a change folder of the working tree: a folder of the `intent` layer with `intent.md`, `spec.md` or `plan.md`.
- An archive file under `.spec-dna/accepted/` belongs to it.
- `spec-dna log` lists it.

A name is the name of one folder, with no space and no leading `.`. A name that is no change has no effect on a rule. The command does not read a record through a link, or a record of more than 256 KiB. With no `spec-dna.toml`, each session is `unassigned`.

### Output

```text
cost: <usd> USD for <n> requests (list price[, estimated][, partial]); prices: built-in <date> | file [<date>]
change <slug or unassigned>: <n> sessions, <usd> USD
  model <model id>: <n> requests, <usd> USD | no price
  role <role>: <usd> USD
  advisor: <n> calls, at least <usd> USD | no price
advisor class <class>: <n> calls, at least <usd> USD | no price
unpriced: <model ids, or none>
```

`--json` prints one object with the keys `version`, `currency`, `prices` (`source`, `date`), `total` (`usd`, `requests`, `estimated`, `partial`), `changes`, `unpriced` and `advisor_classes`. Each item of `changes` has `change` (a slug, or `unassigned`), `sessions`, `usd`, `models` (`model`, `requests`, `tokens`, `usd`), `roles` (`role`, `usd`) and `advisor` (`calls`, `usd_lower_limit`).

- `advisor_classes` lists the classes that have an advisor call ([Advisor calls by class](#advisor-calls-by-class)). Each item has `class`, `calls` and `usd_lower_limit`. The list is empty if the report has no advisor call.
- The text output has USD values with 6 decimals. A USD value of the JSON has at most 6 decimals and no trailing zero.
- The command rounds the cost of each role to 6 decimals. The cost of a change is the sum of its rounded roles, and the total is the sum of the changes. Thus the printed values add up.
- A model row has its own rounded value. The sum of the model rows leaves out the lower limit, and it can differ in the last decimal.
- `total.requests` is the sum of the model rows, so it includes 1 request for each advisor entry.
- `sessions` counts the sessions with a request in the change. A session can be in more than 1 change.
- `tokens.cache_creation` is all cache writes. `cache_write_5m` and `cache_write_1h` are the sums of the parts of the requests that have a split. They are `null` if no request of the row has one.
- A model with no price has the USD value `null`, and `unpriced` lists it. `usd_lower_limit` is `null` if a part of the advisor cost has no price. A part with no price adds nothing to a sum, and the report has the mark `partial`.
- A token count or a sum of USD that does not fit in 64 bits stops at the largest value. The true value is then more than the printed one, and the report has the mark `partial`. The read report stops at the same value, with no mark.
- If a session calls the tool `Agent` and no file of a subagent is there, the command writes a note to stderr. It does this with and without `--json`.

### Advisor calls by class

The rule "consult the advisor only in a change of class `higher-risk`" was text in 0.10.4 and earlier. No hook and no check read it, and the role ended in 0.11.0 ([harness.md](harness.md#the-advisor-role-ended)). The report still shows the calls of past sessions. The report lets a person see whether it holds. It adds the advisor calls of the changes of one class. Each class has one row, in this order, and a class with no advisor call has no row:

| Class | The changes in it |
| --- | --- |
| `higher-risk` | A change with a folder, and the `class` `higher-risk` in its `intent.md` |
| `routine` | A change with a folder, and the `class` `routine` |
| `unknown` | A change with no `intent.md`, or with no valid `class`, or with no folder, such as a finished change |
| `unassigned` | The sessions that no rule ties to a change |

A row has the calls and the lower limit of their price, as the row `advisor` of a change has. A row with a call in `routine` or `unassigned` shows an advisor call outside a change of class `higher-risk`. A `small-fix` has no intent, so it is `unassigned`. The report counts calls. It does not say if a call was right.

### What the cost report cannot prove

- The invoice. The result is a list price. The table has no fixed fee and no discount. It has no price for a tier, a speed or a long request. The price page has a higher price for a `claude-haiku-5-5` prompt of more than 100,000 tokens. The report gives such a request too low a price.
- The cost of the advisor. For a call with no entry, the report gives a lower limit only.
- The exact price of an advisor entry in a session file. It rests on a shape of `usage.iterations` that was seen only in `tool_use_result.usage` of headless stream files of Claude Code 2.1.325 and 2.1.330 ([Facts of the Claude Code format](#facts-of-the-claude-code-format)). No session file with an advisor call confirmed it yet.
- The count of the advisor calls. In a stream file, an `advisor` block can stand for several billed calls. The pair of a block with an entry on another request is by count, not by id.
- That the tie to a change is complete. A session that no rule ties is `unassigned`.
- That a branch names the change by its name. The rule is a convention: a branch with another name gives no change.
- The `Files` of a plan that was edited or deleted after the session. The command reads the plans as they are now.
- The class of a finished change. Its folder is gone, so its advisor calls are in the class `unknown`.
- That a call of the advisor in `routine` or `unassigned` broke the rule. The report shows where the calls are, and a person judges them.
- The record of a change against a branch. A branch that names a change comes before the record and before the change of the parent (the order 2, 4, 5, 6, 3). Thus a checker of change B, in a session whose episodes have the branch of change A, is in A.
- A subagent episode with no timestamp. It has no start, so it takes the change of the record, not the change of its parent, as in 0.8.1.

## Adapters

An adapter converts the transcript format of one agent into a small set of records: prompt, usage, tool call, tool result and advisor call. The analysis does not depend on the format, so a new agent needs only a new adapter. The first line that parses selects the adapter of a file. `--format <name>` selects one adapter for all files.

| Adapter | Format |
| --- | --- |
| `claude-code` | Claude Code JSONL. Subagents write their own files, with `isSidechain` set. The adapter reads the file read, edit, search and shell tools by their names. |

To add a format, implement the `Adapter` trait in `src/transcript.rs` and add it to `ADAPTERS`. Map the tools of the agent to the targets `Read`, `Write`, `Search` and `Shell`.

### Facts of the Claude Code format

The cost report reads these keys. Local session files of Claude Code 2.1.319 showed them on 2026-11-25, except `gitBranch` (see its row).

| Key | What the adapter takes | Seen in these files |
| --- | --- | --- |
| `message.usage.cache_creation.ephemeral_5m_input_tokens` and `ephemeral_1h_input_tokens` | The split of the cache writes | Both keys in each request. Their sum was `cache_creation_input_tokens` |
| `attributionAgent`, on a line with `isSidechain: true` | The type of the subagent | In each subagent file, but not on each assistant line. The same type was also in `agentType` of `agent-<id>.meta.json` and in `input.subagent_type` of the `Agent` call. The adapter does not read these 2 places |
| `message.usage.iterations` | The advisor entries (type `advisor_message`) and the first entry of type `message` | In almost each request |
| A `server_tool_use` block with the name `advisor` | A call of the advisor | No session file had one |
| `gitBranch`, on a `user` or `assistant` line | The branch of the agent. It ties an episode to a change ([Changes](#changes)) and is never printed | A non-empty string on each such line of 12 local session files of Claude Code 2.1.332 (6 main files and 6 subagent files) on 2026-11-30 |

The file of a forked subagent can repeat a request of its parent as an early copy. In Claude Code 2.1.319, such a copy had the same input and cache counts, fewer output tokens, and no `iterations` and no `server_tool_use`. The command keeps the usage of the parent ([Count](#count)).

A comparison used headless sessions of Claude Code 2.1.319 with no call of the advisor. For each session, the total of `--cost` agreed with the cost record of Claude Code. Without the rule for an early copy, the only difference came from such a copy.

None of these session files had a call of the advisor. Headless stream files of Claude Code 2.1.325 and 2.1.330 had usage objects with such a call, in `tool_use_result.usage`:

- `iterations` listed `message`, `advisor_message` and `message`.
- Each top count was the sum of the `message` entries. Thus the top counts had no advisor tokens.
- Each `advisor_message` entry had its model and its tokens. In some files, their sums were the advisor counts of the result of the run.
- The context of the first `message` entry was smaller than the input of the advisor in each object. The context of both entries together was larger.

In a stream file, `message.usage` has no `iterations`, and its counts are not final. So a stream file is not the format that the adapter reads.

## Limits

- The command does not map a shell command that reads a file through a variable, a glob or a wrapper program.
- A read of a long file that a tool truncates without a line range counts as a full read.
- The cost report does not see a spec-dna command that runs through another program, such as `cargo run`, so it names no change.
- The format of agent transcripts can change without notice. A test with synthetic transcripts covers the fields that the adapter reads.

Next: [Demo: a new project](demo.md).
