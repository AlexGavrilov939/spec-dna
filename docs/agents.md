# Agents

This page lets you set up spec-dna for your coding agent. It works with any agent that can run a shell command, and each agent has its steps and its instruction file. It also gives the parts that an adapter adds for one agent, and what each agent gets. Read it when you choose the agent files in `spec-dna init`.

## The steps of an agent

The agent follows these steps in each task:

1. At the start of the task, also for a question, it runs 2 or 3 searches with `spec-dna context --query "<words>"` before a text search. It writes 2 to 4 words in each search, not the whole question: identifiers from the code and terms in the language of the documents. It reads a section with `spec-dna show <id>#<anchor>`. Before it answers on the subject of a rule marked `not the text`, it reads the rule with `spec-dna show <id>` ([commands.md](commands.md#the-short-entry)).
2. Before it edits code or documents, it runs `spec-dna context <file>...` for the files that it will change. It reads the sections of the output first.
3. Before a commit, it runs `spec-dna check`. Exit code 1 means a new error, and the agent fixes it.

These are the steps of `standard` and `strict`. The text of `lite` has no search, so a `lite` agent starts at step 2.

For a change of the requirements, the agent also follows the change lifecycle: `spec-dna new intent`, `spec-dna next` and `spec-dna finish`. [The change guide](guides/change.md) gives the steps.

## Instruction files

`init` writes these steps as one line into the instruction file of the agent. In `standard` and `strict`, the line also tells the agent to run `spec-dna show <id>` before it answers on the subject of a rule marked `not the text`. It names the command `spec-dna skill show <name>`, not the 5 disciplines, and a short form of the approval rule. In `lite`, the line names the 5 rules of the disciplines, the command and the whole approval rule. Question 10 of `init` chooses the files: `agents-md`, `claude-md` and `skill`. In `standard` and `strict`, it also has the value `agents-skills` ([The copies in `.agents/skills/`](#the-copies-in-agentsskills)).

The default of question 10 depends on the profile:

- `standard` and `strict`: `agents-md`, `claude-md` and `skill`. A new configuration writes `AGENTS.md` also when `CLAUDE.md` exists and `AGENTS.md` does not.
- `lite`: `claude-md` and `skill`. `lite` adds `agents-md` when `AGENTS.md` exists, or when `CLAUDE.md` does not exist.
- No profile chooses `agents-skills` by default.

If `CLAUDE.md` imports `AGENTS.md`, `CLAUDE.md` gets no second copy of the line.

Claude Code reads `AGENTS.md` only when no `CLAUDE.md` exists. So the line in an `AGENTS.md` next to a `CLAUDE.md` adds no byte to a request of Claude Code. One exception: the user setting `claude-md-and-agents-md` loads both files. A request then has 400 bytes or fewer more.

| Agent | Instruction file | Note |
| --- | --- | --- |
| Codex | `AGENTS.md` | Codex reads `AGENTS.md` from the repository root to the current folder |
| Cursor | `AGENTS.md` | Cursor also reads `.cursor/rules` |
| Gemini CLI | `GEMINI.md` | Gemini CLI reads `AGENTS.md` only when the setting `context.fileName` names it. Copy the line from `AGENTS.md` into `GEMINI.md`, or set `context.fileName` |
| Claude Code | `CLAUDE.md` | The Claude Code adapter writes this line |
| Another agent | The file that the agent reads | Copy the line from `AGENTS.md` into that file |

The line is short, because each agent request sends it again. It has 400 bytes or fewer, with its marker. `init` prints the bytes that it adds to each request.

The profile gives the text of the line. It names these items:

- The commands of each task: `spec-dna context <files>` before an edit, and `spec-dna check` before a commit. In `standard` and `strict`, also `spec-dna context --query "<words>"` at the start of each task or question.
- The 5 disciplines. In `standard` and `strict`, the line names none of them: `spec-dna skill list` names the skills `tdd`, `debug`, `verify`, `review` and `execute`, and the adapter skill keeps their rules. In `lite`, it names each rule with its skill: test first (`tdd`), cause first (`debug`), proof before done (`verify`), review is data (`review`) and isolated work (`execute`). [harness.md](harness.md#disciplines) gives the rules.
- The command `spec-dna skill show <name>`. It prints the text of a skill. An agent with no skill folder runs it for the step that `spec-dna next` names.
- The approval rule: an agent writes an approval commit only when the owner says so explicitly in the chat.

The line never imports another file.

A project with the table `[system]` ([config.md](config.md#the-table-system)) has 1 more paragraph, at the end of the adapter skill `.claude/skills/spec-dna/SKILL.md` and of its copy in `.agents/skills/`: "The architecture is in the LikeC4 model in `<model>`: read it through `spec-dna context` or the LikeC4 MCP server, and change it only inside a change." The line of the instruction files does not get it, because it has 400 bytes or fewer. `init` and `upgrade` write the paragraph, and `check` gives SD502 for a skill that lacks it. A project with no table has the skill of 0.11.0, byte for byte.

## Adapters

An adapter is a part of spec-dna for one agent. Each agent gets the adapter of its instruction file: `agents-md` or `claude-md`. Claude Code also gets the `skill` adapter and the `claude-code` adapter of the harness, the evals and the transcripts. Another agent gets the skills only with the key `agents-skills`.

| Part | Another agent | Claude Code |
| --- | --- | --- |
| The instruction line | `AGENTS.md` | `CLAUDE.md` |
| The spec-dna skill, with the full procedure | `.agents/skills/spec-dna/SKILL.md`, only with `agents-skills`. Else not written | `.claude/skills/spec-dna/SKILL.md` |
| The skills of the workflow pack | `.agents/skills/spec-dna-<skill>/SKILL.md`, only with `agents-skills`. Else not written | `.claude/skills/spec-dna-<skill>/SKILL.md` ([harness.md](harness.md#the-workflow-pack-and-reviewmd)) |
| Roles with their models, hooks and `REVIEW.md` | Not written | The harness at the level `lean` or `full` ([harness.md](harness.md)) |
| Evals of the agent setup | Not written | `spec-dna eval run` starts headless Claude Code ([evals.md](evals.md)) |
| Token and read counts of sessions | Not available | The `claude-code` adapter of `spec-dna transcript` ([transcript.md](transcript.md)) |

`check` compares each generated file of an adapter with the configuration (SD501, SD502). Thus the files of an adapter agree with `spec-dna.toml`.

## The copies in `.agents/skills/`

Claude Code reads the skills of a project from `.claude/skills/` only. Codex and Gemini CLI read them from `.agents/skills/` only. The key `[harness] agents-skills = true` makes `init` and `upgrade` write both folders:

- `.agents/skills/spec-dna/SKILL.md` has the bytes of the adapter skill of `.claude/skills/spec-dna/SKILL.md`.
- `.agents/skills/spec-dna-<skill>/SKILL.md` has the bytes of the same skill in `.claude/skills/`, for each name of `skills`.
- Each copy is a real file. spec-dna writes no symbolic link.
- At the level `none`, the skills of `skills` go into `.agents/skills/` only.
- A copy is a generated file. Do not edit it. `check` reports an edit as SD501 ([harness.md](harness.md#check)).

The key decides, not the profile. A `lite` project that sets the key gets copies with the text of 0.7.1. With `agents-skills = false` or with no key, `init` writes no copy in `.agents/`. With `false`, `init` and `upgrade` remove each copy that has no hand edit ([init.md](init.md#the-copies-in-agentsskills)).

### The limit of the duplicate test

`init` does not turn the key on by default. The reason is a limit of the test:

- The test ran on 2026-12-06 with Codex 0.162.1 and Gemini CLI 0.68.0. It put one skill name in `.claude/skills/` and in `.agents/skills/`. It listed the skills with `codex debug prompt-input` and `gemini skills list`, and it called no model.
- Codex and Gemini CLI each read `.agents/skills/` and not `.claude/skills/`. Each listed the shared name once.
- Copilot, Amp, opencode and Cursor read both folders. No test ran for them, because the machine of the build had none of them. Nobody tested whether they list one skill once.
- In the worst case, such an agent lists each skill 2 times. A request then has 1,084 to 1,456 bytes more.

For this reason, a team of these 4 agents sets `agents-skills = true` by hand, or sets no key. A team of Claude Code and one of these 4 agents gains nothing from the copies, because the agent already reads `.claude/skills/`. Such a team sets `agents-skills = false` or sets no key.

## What each agent gets

The common standards for agents define no hook and no subagent. So the hooks, the agent files and the settings of spec-dna are for Claude Code only. For another agent, each control rests on text, or on a check in CI. The tables below say which.

### The folders of skills

| Agent | Folders of the project | One name in both folders |
| --- | --- | --- |
| Claude Code | `.claude/skills/` | Does not apply: it reads one folder |
| Codex | `.agents/skills/` | Tested: one entry. It does not read `.claude/skills/` |
| Gemini CLI | `.agents/skills/` and `.gemini/skills/` | Tested: one entry. It does not read `.claude/skills/` |
| Amp | `.agents/skills/` and `.claude/skills/` | Not tested. The manual of Amp says that it uses the first skill, from `.agents/skills/` |
| opencode | `.claude/skills/` and `.agents/skills/` | Not tested. The documents of opencode say that it uses the later skill, from `.agents/skills/` |
| Copilot | `.github/skills/`, `.claude/skills/` and `.agents/skills/` | Not tested. The documents of Copilot say nothing |
| Cursor | `.agents/skills/`, `.cursor/skills/` and `.claude/skills/` | Not tested. The documents say nothing. Not verified for Cursor, because the page that serves its address names another product |

With the copies, a request of Codex or Gemini CLI has more bytes for the listing of the skills. In `standard` and `strict`, the count is 1,084 bytes for the 8 skills that are on by default, and 1,456 bytes for the 11 skills. Each count includes 136 bytes for the adapter copy. In `lite`, the adapter copy has 111 bytes. Each agent counts these bytes in its own format. A request of Claude Code does not change.

### The words of Claude Code in the skill texts

A copy keeps the bytes of its skill. Thus each `h:` hash stays, and each verdict of [the evals](evals.md) stays valid. The copies have these words of Claude Code:

| Place | Text | For another agent |
| --- | --- | --- |
| `execute`, the description and the step that starts the task | "a fresh subagent" | Many agents have subagents. An agent with none does the task itself, with the same brief |
| `review`, step 1 | "Start one agent `acceptor` with that prompt" | Start a subagent, or a new session of the agent, with the prompt. The prompt is a shell command line, so each agent can run it |
| `review`, step 1 | `claude --agent acceptor '<prompt>'` | Claude Code only. Another agent starts a new session with the prompt in its own way |
| `review`, step 5 | "start one agent `acceptor` with its prompt" | The same as step 1 |
| `review`, the list "Do not report" | `.claude/skills/spec-dna/SKILL.md` and `.claude/settings.json` | The list does not name `.agents/skills/spec-dna/SKILL.md`. A workflow copy has the harness marker, so the list covers it. A reviewer can report the adapter copy, at most as a Nit |

For another agent, spec-dna writes no agent file:

- The acceptor. Another agent runs the prompt `cd '<root>' && spec-dna accept <slug> --brief` in a second session. `spec-dna next` prints this prompt. `finish` needs the record, as for Claude Code.
- The gate reads the record, not the session. The fields `session` and `agent` are claims, so the gate cannot see that a second session wrote the record. This limit holds for Claude Code too.
- The verifier. The skill `verify` holds the steps. Another agent runs them in the same session or in a second session. No tool list limits it to read and run.

### The controls of the Claude Code adapter

For another agent, each control below has the effect that the last column gives. "text only" means that a sentence in a file of the agent is the whole control, and no program checks it.

| Control of the Claude Code adapter | What it does | For another agent |
| --- | --- | --- |
| Hook `protect-tests` | Asks before an edit of a tracked test file on a fix branch | No control. The review of the pull request is the only check |
| Hook `protect-approvals`, the status rule | Denies an approval commit of an agent | text only: the approval sentence of the line of `AGENTS.md`. `check` cannot tell an agent from the person, because the agent commits with the identity of the person. The code host stays the control ([ADR 0012](adr/0012-approval-in-the-branch.md), [ADR 0018](adr/0018-approval-by-a-person.md)) |
| Hook `protect-approvals`, `acknowledged-by` and `.spec-dna/accepted/` | Denies an entry of an agent, and an edit of an archived record | text only: the sentence "Never add an entry to `acknowledged-by`" of each skill of `standard` and `strict`. The skills of `lite` have the text of 0.7.1 and no such sentence. In CI, SD932 reports an entry that does not count (with `approval = "branch"`), and SD935 reports an edit of `.spec-dna/accepted/`. Neither can tell an agent from the person |
| Hook `protect-approvals`, rule D | Limits the acceptor to the commit of its record | text only: the text of the brief. In CI, SD932 checks each record commit with `approval = "branch"` |
| Hook `fanout-cap` | Asks before a large workflow | Does not apply: the hook reads the tool `Workflow` of Claude Code |
| Hook `context-meter` | Tells the size of the context | No message, and no text rule |
| Hook `subagent-card` | Gives each subagent the card | text only: the main session pastes the card into the brief ([harness.md](harness.md#task-brief)) |
| Hook `return-state` | Asks again for a state line | text only: step 3 of `execute`. No second request |
| Hook `fix-limit` | Gives a message after 3 failed fixes | text only: the skill `debug`, and the rule "Cause first" of the spec-dna skill and of the line of `lite`. No count |
| Agent files and settings | The model of each role, the tool lists of `verifier`, `acceptor` and `Explore`, `omitClaudeMd`, `permissions.deny` and the replacement of `Explore` | The settings of the other agent. spec-dna writes none |

These gates need no hook, so they stay for each agent: `check`, `finish`, SD910, SD927 to SD942, SD503 and SD913. CI runs them.

### What the tables do not prove

- The evals do not cover another agent. `eval run` starts Claude Code only ([ADR 0011](adr/0011-entry-points.md)). So no verdict measures a skill in another agent, and SD507 reads the verdicts of Claude Code.
- Nothing proves that another agent selects a spec-dna skill by its description.
- Nothing proves that an agent reads the words of the table of the skill texts as the table says.
- Nothing proves that a skill folder in `.agents/skills/` works in Zed, Windsurf or Devin.
- The result of the duplicate test holds for the 2 versions and the date that it names. Codex and Gemini CLI change often.

## Files that other agents also read

Some agents read the files of another agent:

- Cursor also loads the skills in `.claude/skills/`, so it sees the spec-dna skill.
- Cursor can also load the hooks of `.claude/settings.json`. These hooks are for Claude Code. Do not use them in Cursor.

## Add an agent

To use spec-dna with an agent that is not in the table, do these steps:

1. Make sure that the agent can run `spec-dna` in a shell, in the root of the repository.
2. Copy the spec-dna line from `AGENTS.md` into the instruction file of the agent.
3. Give the agent a task that edits a file. Make sure that it runs `spec-dna context` before the edit and `spec-dna check` before the commit.

`spec-dna transcript` can measure the sessions of another agent only through an adapter of its format. [transcript.md](transcript.md#adapters) describes how to add one.

Next: [Claude Code harness](harness.md).
