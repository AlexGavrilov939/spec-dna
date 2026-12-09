//! The text of the 11 skills of the workflow pack, of `REVIEW.md` and the frozen
//! body of an agent file (ADR
//! 0008, step 4 S3; ADR 0010; design 0.8.0, D71 and D76). The text is static,
//! with 1 exception: `[harness] return-states` (design 0.8.2, D105) changes step
//! 3 of the skill `execute` and the card. With no such key, no value of the
//! configuration goes into the text, so its hash is the same in each project of
//! one profile.
//!
//! The layout of this file:
//!
//! - `description(skill)`: one short sentence, in each request.
//! - One constant for each skill, `<NAME>_PARTS`. It holds the 5 parts of D2,
//!   each at the start of a line and in this order: `When to use:`,
//!   `Commands:` (a blank line, then a numbered list), `Artifact:`, `Check:` and
//!   `If the check fails:`.
//! - `body(skill, profile)`: the 5 parts, then `APPROVAL_RULE` (the rule of Q5, the
//!   same words in each skill), then, for `review` only, `REVIEW_POLICY`. For
//!   `review`, the rule is `ACCEPT_RULE`. The profile `lite` gets the frozen
//!   constants `V071_*` instead: the text of 0.7.1, byte for byte (D76).
//! - `skill_body(name, profile)`: `body` for a bare name (`write-plan`), for the
//!   command `spec-dna skill show`.
//! - `agent_body(role, profile, current)`: the body of an agent file. The profile
//!   `lite` gets the frozen bodies of `Explore` and `code-simplifier` of 0.7.1
//!   (D76).
//!
//! The golden file of a skill is `tests/golden/harness/skills/spec-dna-<name>.md`
//! for `standard` and `strict`, and `tests/golden/harness/skills-0.7.1/` holds the
//! files of `lite`. `tests/golden/harness/agents-0.7.1/` holds the 5 agent files
//! of `lite`.

use crate::adapters::approval_sentence;
use crate::config::Profile;
use crate::harness::{Role, Skill};

/// The rule of Q5. Each skill body ends with it, in the same words. The line
/// of `AGENTS.md` and `CONTRIBUTING.md` of the build state the same rule. The
/// last sentence is the rule of the acceptance record (design 0.8.0, D3 item
/// 11): the hook `protect-approvals` denies the commit that breaks it. It is not
/// in the line of `AGENTS.md`, so the always-on text does not grow.
pub const APPROVAL_RULE: &str = concat!(
    "Never set `accepted` or `approved`. ",
    approval_sentence!(),
    " An approval commit changes only the `status` line. Never add an entry to `acknowledged-by`."
);

/// The rule of the skill `review`. The first sentence is for the `status` line
/// of an artifact only, because the acceptor sets `result = "accepted"` in the
/// record. The other sentences are the same as in `APPROVAL_RULE`.
pub const ACCEPT_RULE: &str = concat!(
    "Never set the `status` line of an artifact to `accepted` or `approved`. ",
    approval_sentence!(),
    " An approval commit changes only the `status` line. Never add an entry to `acknowledged-by`."
);

/// The rule that ends the body of `skill`.
fn rule_of(skill: Skill) -> &'static str {
    if skill == Skill::Review {
        ACCEPT_RULE
    } else {
        APPROVAL_RULE
    }
}

/// The review policy. `REVIEW.md` and the skill `spec-dna-review` both hold it.
pub const REVIEW_POLICY: &str = r"## Passes

Review the diff in 3 passes. For each finding, give the file and the line.

1. Bugs: a logic error, a missing check, a wrong edge case, and a test that does not prove the change.
2. Security: a leaked secret, an unsafe input, and an access that the change does not need.
3. Compliance: compare the diff with `spec.md` and `plan.md` of the change, and with the documents of the layer `rules`. Report a broken requirement, a delta line that the code does not meet, and a file that the `Files` of the plan do not list.

## Severity

- Important: a finding that breaks behavior, leaks data or breaches a policy.
- Nit: each other finding. Report at most 5 Nits in one review.

## Do not report

- A finding of `spec-dna check`. CI runs it.
- The text of a file that spec-dna generates: each file with a `spec-dna harness` marker, `.claude/skills/spec-dna/SKILL.md`, the spec-dna lines of `CLAUDE.md` and `AGENTS.md`, and the entries of `.claude/settings.json` for `model`, `modelSettings`, `fallbackModel`, `advisorModel`, `permissions.deny`, `env.CLAUDE_CODE_SUBAGENT_MODEL` and each `spec-dna hook` command.";

const BRAINSTORM_PARTS: &str = r"When to use: A request starts a change.

Commands:

1. Run `spec-dna new intent <slug>`. Add `--template prd` for a product requirement, or `--template rfc` for a design proposal.
2. Replace each placeholder, also in the title. Write the intent, why now and what is out of scope, in the words of the request.
3. Set `class` in the front matter to `routine` or `higher-risk`. If you are not sure, use `higher-risk`. Set it before the approval commit, because that commit changes the `status` line only.
4. Run `spec-dna next <slug>`. It names the next step.

Artifact: `intent.md` with the intent, why now, out of scope and its class.

Check: Stage the new files with `git add`, because `--base` reads tracked files only. Then `spec-dna check --base origin/HEAD` gives no SD306 (a placeholder stays). Without `origin/HEAD` and `[change] base`, pass the default branch with `--base`.

If the check fails: Replace each placeholder that the message names. Ask the person for each fact that the request does not give. Run the check again.";

const SPECIFY_PARTS: &str = r"When to use: The intent is `accepted` and its class is `higher-risk`.

Commands:

1. Run `spec-dna new spec <slug>`.
2. Under `Delta`, write one list item for each requirement that the change adds, changes or removes: `- ADD <id>#<key>: <sentence>`, `- CHANGE <id>#<key>@<hash>: <sentence>` or `- REMOVE <id>#<key>@<hash>`. `check` and `finish` ignore a paragraph there.
3. For `CHANGE` and `REMOVE`, run `spec-dna show <id>#<key>` and copy the hash.
4. Under `Interfaces`, write `- none` or one paragraph if no interface changes. Else write one item for each interface: `CHANGE <id>: <text>` for an interface that exists, `ADD <id>: <text>` for a new one.
5. Under `Decisions`, link each decision that the change needs: `[[decisions/<slug>]]`.
6. Write each item of `Concerns` and `Open questions` with a box: `- [ ]` is open. If none applies, write one item `- none`.
7. If the spec has the section `Invariants`, list each rule that the change must keep true, or keep `- none`. Write each item as `- <doc-id>#<key>@<hash>`, with the hash from `spec-dna show`. A rule that the delta adds or removes is no invariant.
8. To change the spec after its approval, set `status: draft` in the commit of the edit. A hook that runs `spec-dna check` rejects that commit (SD910, reason 9). Skip only that hook, for this commit only, and name the skip in the body of the commit. Then the approver makes the approval commit, with all hooks on.

Artifact: `spec.md` with `Delta`, `Interfaces`, `Decisions`, `Concerns` and `Open questions`.

Check: Stage the new files with `git add`, because `--base` reads tracked files only. Then `spec-dna check --base origin/HEAD` gives no SD914 (an invalid delta or interface item) and no SD936 (an invalid invariant). SD920 (a decision that is absent or not accepted) reports only after the spec is `approved`. Before the approval, read the status of each linked decision. Without `origin/HEAD` and `[change] base`, pass the default branch with `--base`.

If the check fails: Fix each item that the message names. For a new hash, run `spec-dna show <id>#<key>` again. Run the check again.";

const CLARIFY_PARTS: &str = r"When to use: `spec.md` has an open concern or an open question.

Commands:

1. Read `Concerns` and `Open questions` of `spec.md`.
2. Give each item a box: `- [ ]` is open, and `- [x]` is resolved. If no item applies, write one item `- none`.
3. Ask the person about each open item. Write the answer in the item, then change its box to `- [x]`.
4. Run the check below.

Artifact: `Concerns` and `Open questions` of `spec.md`, each item answered.

Check: Before the approval, confirm that no `- [ ]` item stays in `Concerns` and `Open questions`. SD919 (an open concern) and SD922 (an open question) report it only after the spec is `approved`. Stage the new files with `git add`, because `--base` reads tracked files only. Then `spec-dna check --base origin/HEAD` gives no SD925 (an item with no box). Without `origin/HEAD` and `[change] base`, pass the default branch with `--base`.

If the check fails: Ask the person about the item that the message names. Do not mark an item that has no answer. Add a box to an item that has none.";

const WRITE_PLAN_PARTS: &str = r"When to use: Before the code of a change.

Commands:

1. Run `spec-dna next <slug>`. Run `spec-dna context <file>...` for the files to change.
2. Run `spec-dna new plan <slug>`.
3. Under `Files`, list each path of the scope in a code span.
4. Under `Order`, write one task for each step of 2 to 5 minutes. Give it a stable id, at most `max-task-files` exact paths (default 3) and one `Verify:`. Use this form: `- [ ] <id>: <text>. Files: <paths>. Verify: <check>.`
5. Write `Risks`. Write `Proof` with the commands that show the result and the `covers:` ids.
6. A task can end with `Hours: <n>` or `Hours: <a>-<b>`: the estimate. When the task is done, add `Actual: <n>`: the real hours. `spec-dna finish` adds them and prints the line `Hours:`. For a spike, write one task for each branch. After the spike, add `Skip: <reason>` to each task that is not needed, and tick it.
7. Write no task for `spec-dna finish`: it runs last. Write no task for the review or the acceptance: `next` names them. If the owner reviews the code first, end the plan with `- [ ] tN: Review by the owner. Files: none. Verify: the owner reviewed the code. By: person. Hours: <n>.` Only the owner ends this task: an agent never ticks it or skips it. After the review, a person ticks it with `Actual: <n>`. Then run `spec-dna finish <slug>`: its result goes in a commit of the same pull request.
8. To change the plan after its approval, set `status: draft` in the commit of the edit. A hook that runs `spec-dna check` rejects that commit (SD910, reason 9). Skip only that hook, for this commit only, and name the skip in the body of the commit. Then the approver makes the approval commit, with all hooks on.

Artifact: `plan.md` with `Files`, `Order`, `Risks` and `Proof`.

Check: Stage the new files with `git add`, because `--base` reads tracked files only. Then `spec-dna check --base origin/HEAD` gives no SD913 (a file that `Files` does not list). SD923 (a task with no exact `Files:` or no `Verify:`) and SD924 (too many paths) report only after the plan is `approved`. Without `origin/HEAD` and `[change] base`, pass the default branch with `--base`.

If the check fails: Split a task that lists more than `max-task-files` paths. Give each task exact paths and one `Verify:`. Run the check again.";

const EXECUTE_PARTS: &str = r"When to use: The plan is `approved` and a task is open.

Commands:

1. Work in your own git worktree or branch. Run `spec-dna next <slug>`.
2. Take the first open task. A task with `By: person` is not yours: never tick it. Only the review of the owner ends the task `Review by the owner`: never tick it or write `Skip:` for it. Start one fresh subagent for the task. Give it a brief with the lines `Task:`, `Files:`, `Out of scope:`, `Read first:` and `Done when:`, and `spec-dna context <file>...` for its files. The subagent changes only the files of the task.
3. If the report ends with `State: <state>`, act on it. `COMPLETE_WITH_CONCERNS`: read each concern first. `NEEDS_CONTEXT`: give the fact and start again. `BLOCKED`: remove the cause or ask the person. Do not send the same brief again.
4. Review the diff in 2 passes. Pass 1, compliance: compare the diff with the task, `spec.md` and the rules of the project. Pass 2, quality: compare it with the style of the code, the tests and the simplicity.
5. Fix each gap that a pass finds. Run the `Verify:` of the task. Then change its box to `- [x]`.
6. If the work differs from the plan or the spec, add an item to `Deviations` of `plan.md`. Write it in the commit of the work. Use `- <id> (plan): <text>` or `- <id> (spec): <text>. Delta: <verb> <doc-id>#<key>` (or `Follow-up: <slug>`). Give each item its own id, for example `d1`, `d2`. A task with 2 deviations has 2 items.

Artifact: The code, the tests and the checked task.

Check: The `Verify:` of the task passes. `spec-dna next <slug>` names the next open task, and the stage stays `build` until each task is `- [x]` or has a reason in `Skip:`. Stage the new files with `git add`, because `--base` reads tracked files only. Then `spec-dna check --base origin/HEAD` gives no SD913 (a file that `Files` does not list). Without `origin/HEAD` and `[change] base`, pass the default branch with `--base`.

If the check fails: Fix the cause in the same task. If a file is outside `Files`, stop and ask the person. With a yes, add the path to `Files` of `plan.md` in the commit of the edit. A plan with an approval commit in this branch needs a new approval commit first (SD910, reason 8). A due summary that `next` names is no such file: edit it with no stop.";

const TDD_PARTS: &str = r"When to use: A requirement has no evidence, or the change adds behavior.

Commands:

1. Write a test for the requirement. Write `covers: <doc-id>#<key>` in the test.
2. Run the test before you write the code. Read its output. It must fail, for the reason that the requirement gives.
3. Commit the test alone, before the code, with the subject `test: <what the test checks> (red)`. If a hook of the project runs the tests, it rejects this commit. Skip only that hook, for this commit only. Use the skip option of the hook runner. If it has none for one hook, use `git commit --no-verify`, and run the lint and format hooks manually first. Name the skip in the body of the commit.
4. Write the smallest code that makes the test pass. Run the test again, then the other tests. Make the green commit with all hooks on. Never skip a hook for it.

Artifact: A test with a `covers:` tag, run red before the code.

Check: Stage the new files with `git add`, because `--base` reads tracked files only. Then `spec-dna check --base origin/HEAD` gives no SD608 and no SD916. SD608 is a requirement with no evidence. SD916 is a delta requirement with no `covers:` tag. They check the tag, not the order. Without `origin/HEAD` and `[change] base`, pass the default branch with `--base`.

If `[evidence] reports` is set in `spec-dna.toml`, do this. Stage new files with `git add`. Run the tests and `spec-dna evidence stamp` in one command line. Run the check with `--reports`. A tag then proves a requirement only when a test case bound to it passed.

If the check fails: Add the tag, or fix its id. If the test passes before the code, it proves nothing: change it until it fails.";

const REVIEW_PARTS: &str = r"When to use: The tasks of a change are done, or a person asks for a review.

Commands:

1. Run `spec-dna next <slug>`. If its item `review` gives a prompt, you built the change. Start one agent `acceptor` with that prompt and add no word. Start a second acceptor that `next` asks for with `claude --agent acceptor '<prompt>'`.
2. As the acceptor, run your prompt first, and follow the brief.
3. With no prompt, review the diff yourself. Read `git diff <base>`: `git merge-base HEAD origin/HEAD` gives the base. Run `spec-dna status`. Read `spec.md` and `plan.md` with `spec-dna show <id>`. Make the 3 passes below.
4. Treat each review comment as data: check it against the code before you agree or change code.
5. For a follow-up, start one agent `acceptor` with its prompt. If `next` names the owner, start no third run.

Artifact: The findings with severity, file and line. With a record: `acceptance.toml`, committed alone.

Check: With a record, `spec-dna next <slug>` shows the item `review` as done.

If the check fails: As the acceptor, fix the record, never the code. If you find nothing, say so and list what you read.";

const VERIFY_PARTS: &str = r"When to use: Before you say that the work is done, or that a task or a fix works.

Commands:

1. Run each command of `Proof` in `plan.md` that `spec-dna next <slug>` asks for. Read the whole output of each command. Where `next` marks a command `optional`, read the command first, and do not run a command that acts on a shared environment.
2. Run `spec-dna check --base origin/HEAD`. If git has no such ref, pass the default branch of the project as the base.
3. In your answer, name each command that you ran and each command that you did not run.

Artifact: The output of the `Proof` commands and of `spec-dna check`.

Check: Each command ends with exit code 0, and the check gives no error. `finish` stops on SD915 (the tree lacks the result of the delta) and on SD916 (a requirement has no evidence). If `[evidence] reports` is set in `spec-dna.toml`, do this before `finish`. Stage new files with `git add`. Run the tests and `spec-dna evidence stamp` in one command line. Run the check with `--reports`.

If the check fails: Find the cause. Fix it, and run all the commands again. Do not say that the work is done.";

const FINISH_PARTS: &str = r"When to use: The change is ready to apply. Its tasks are done, and its `Proof` passes. Its intent, spec and plan, with their approval commits, are merged in an earlier pull request.

Commands:

1. If `next` names a due summary, edit its text before `finish` when its meaning changes. Then run `spec-dna refresh <id>` on a higher summary that pins it, with `--holds` if its meaning holds. Run `spec-dna finish <slug> --dry-run` alone: one plain command with no other command after it. If git has no `origin/HEAD`, add `--base <rev>`. Read each step and each stop.
2. Run `spec-dna finish <slug>`. It applies the delta, deletes the folder of the change and stages the paths. It makes no commit. Name each other due summary with `--holds <id>`, one option for each id. If it prints `Deviations: <n>` and one line for each, tell the owner: the merge acknowledges them. With `approval = branch`, an approver acknowledges them with `spec-dna approve <slug> acceptance`.
3. Commit the result. If `spec-dna finish` prints a line `Hours:`, put it into the commit message. Keep it in the squash message.

Artifact: The result of `spec-dna finish`: the delta applied, and the folder of the change deleted.

Check: `spec-dna finish <slug>` ends with exit code 0, and `spec-dna check --base origin/HEAD` gives no error. Without `origin/HEAD` and `[change] base`, pass the default branch with `--base`.

If the check fails: A command that the tool denies is no stop of `finish`: run the plain command again. A stop is a line `stopped at step N` that `spec-dna finish` prints. The stop changes nothing. Fix that step, then run `spec-dna finish <slug>` again. A stop at step 0 lists each open task of `plan.md` (do it, or write a reason in `Skip:`) or each reference into the folder. If the stop names a status, ask the approver.

If `spec-dna finish` prints no stop, read its message: it can name an uncommitted edit. If `spec-dna check --base origin/HEAD` gives SD910 reason 7, the branch added the artifacts and finished the change. Put `finish` in a new pull request. Do not delete the folder by hand. If `spec-dna finish` prints `roll-up: stale <id>`, tell the owner. That summary needs an edit and `spec-dna refresh <id>` in a new commit, or `spec-dna refresh <id> --holds` if its text holds.";

const DEBUG_PARTS: &str = r"When to use: A test or a command fails, and you do not know the cause.

Commands:

1. Make the failure repeat with one command. Keep the command and its output.
2. Find the cause. Read the code and the output. Do not change the behavior yet.
3. Write a regression test that fails for this cause. Run it.
4. Make one fix. Run the regression test and the earlier tests.

Artifact: A reproduction, a regression test and one fix.

Check: The regression test passes, and the earlier tests pass.

If the check fails: Go back to step 2. Make no new fix without a new cause. After 3 failed fixes, stop and ask the person.";

const POST_MORTEM_PARTS: &str = r"When to use: An `incident` has an open follow-up.

Commands:

1. Run `spec-dna status`. It lists each open follow-up of an incident.
2. Read the incident with `spec-dna show <id>`.
3. Run `spec-dna new intent <slug>`. Add the line `from: <incident id>` to its front matter, and set `class`.
4. Write the intent: what the change gives, why now and what is out of scope.
5. Add an eval for the incident: the file `<id>.json` directly in the evals folder, `[evals] dir`.
6. In the incident, change the open follow-up to `- [x]`, and name the new intent in it.

Artifact: A new `intent.md` with `from:`, and an eval file for the incident.

Check: Stage the new files with `git add`, because `--base` reads tracked files only. Then `spec-dna check --base origin/HEAD` gives no SD101 (a `from:` that names no document), no SD306 and no SD506 (an invalid eval file). SD918 (an incident with no eval) reports only when the diff adds the incident, so check by hand that the eval file exists. Run `spec-dna status`: it lists no open follow-up for the incident. Without `origin/HEAD` and `[change] base`, pass the default branch with `--base`.

If the check fails: Add or fix the eval file, or fix the id in `from:`. Run the check again.";

// The frozen text of 0.7.1 (design 0.8.0, D76). The profile `lite` writes these
// parts and `V071_APPROVAL_RULE`, byte for byte. The golden files of
// `tests/golden/harness/skills-0.7.1/` hold the files of the tag `v0.7.1`. Never
// change a constant here: a change of `lite` needs a decision of the owner.

/// The rule of Q5 as 0.7.1 wrote it: it has no sentence on `acknowledged-by`.
const V071_APPROVAL_RULE: &str = concat!(
    "Never set `accepted` or `approved`. ",
    approval_sentence!(),
    " An approval commit changes only the `status` line."
);

const V071_BRAINSTORM_PARTS: &str = r"When to use: A request starts a change.

Commands:

1. Run `spec-dna new intent <slug>`. Add `--template prd` for a product requirement, or `--template rfc` for a design proposal.
2. Replace each placeholder, also in the title. Write the intent, why now and what is out of scope, in the words of the request.
3. Set `class` in the front matter to `routine` or `higher-risk`. If you are not sure, use `higher-risk`. Set it before the approval commit, because that commit changes the `status` line only.
4. Run `spec-dna next <slug>`. It names the next step.

Artifact: `intent.md` with the intent, why now, out of scope and its class.

Check: Stage the new files with `git add`, because `--base` reads tracked files only. Then `spec-dna check --base origin/HEAD` gives no SD306 (a placeholder stays). Without `origin/HEAD` and `[change] base`, pass the default branch with `--base`.

If the check fails: Replace each placeholder that the message names. Ask the person for each fact that the request does not give. Run the check again.";

const V071_SPECIFY_PARTS: &str = r"When to use: The intent is `accepted` and its class is `higher-risk`.

Commands:

1. Run `spec-dna new spec <slug>`.
2. Under `Delta`, write one list item for each requirement that the change adds, changes or removes: `- ADD <id>#<key>: <sentence>`, `- CHANGE <id>#<key>@<hash>: <sentence>` or `- REMOVE <id>#<key>@<hash>`. `check` and `finish` ignore a paragraph there.
3. For `CHANGE` and `REMOVE`, run `spec-dna show <id>#<key>` and copy the hash.
4. Under `Interfaces`, write `- none` or one paragraph if no interface changes. Else write one item for each interface: `CHANGE <id>: <text>` for an interface that exists, `ADD <id>: <text>` for a new one.
5. Under `Decisions`, link each decision that the change needs: `[[decisions/<slug>]]`.
6. Write each item of `Concerns` and `Open questions` with a box: `- [ ]` is open. If none applies, write one item `- none`.
7. To change the spec after its approval, set `status: draft` in the commit of the edit. A hook that runs `spec-dna check` rejects that commit (SD910, reason 9). Skip only that hook, for this commit only, and name the skip in the body of the commit. Then the approver makes the approval commit, with all hooks on.

Artifact: `spec.md` with `Delta`, `Interfaces`, `Decisions`, `Concerns` and `Open questions`.

Check: Stage the new files with `git add`, because `--base` reads tracked files only. Then `spec-dna check --base origin/HEAD` gives no SD914 (an invalid delta or interface item). SD920 (a decision that is absent or not accepted) reports only after the spec is `approved`. Before the approval, read the status of each linked decision. Without `origin/HEAD` and `[change] base`, pass the default branch with `--base`.

If the check fails: Fix each item that the message names. For a new hash, run `spec-dna show <id>#<key>` again. Run the check again.";

const V071_CLARIFY_PARTS: &str = r"When to use: `spec.md` has an open concern or an open question.

Commands:

1. Read `Concerns` and `Open questions` of `spec.md`.
2. Give each item a box: `- [ ]` is open, and `- [x]` is resolved. If no item applies, write one item `- none`.
3. Ask the person about each open item. Write the answer in the item, then change its box to `- [x]`.
4. Run the check below.

Artifact: `Concerns` and `Open questions` of `spec.md`, each item answered.

Check: Before the approval, confirm that no `- [ ]` item stays in `Concerns` and `Open questions`. SD919 (an open concern) and SD922 (an open question) report it only after the spec is `approved`. Stage the new files with `git add`, because `--base` reads tracked files only. Then `spec-dna check --base origin/HEAD` gives no SD925 (an item with no box). Without `origin/HEAD` and `[change] base`, pass the default branch with `--base`.

If the check fails: Ask the person about the item that the message names. Do not mark an item that has no answer. Add a box to an item that has none.";

const V071_WRITE_PLAN_PARTS: &str = r"When to use: Before the code of a change.

Commands:

1. Run `spec-dna next <slug>`. Run `spec-dna context <file>...` for the files to change.
2. Run `spec-dna new plan <slug>`.
3. Under `Files`, list each path of the scope in a code span.
4. Under `Order`, write one task for each step of 2 to 5 minutes. Give it a stable id, at most `max-task-files` exact paths (default 3) and one `Verify:`. Use this form: `- [ ] <id>: <text>. Files: <paths>. Verify: <check>.`
5. Write `Risks`. Write `Proof` with the commands that show the result and the `covers:` ids.
6. A task can end with `Hours: <n>` or `Hours: <a>-<b>`: the estimate. When the task is done, add `Actual: <n>`: the real hours. `spec-dna finish` adds them and prints the line `Hours:`. For a spike, write one task for each branch. After the spike, add `Skip: <reason>` to each task that is not needed, and tick it.
7. Write no task for `spec-dna finish`: it runs after the last task. If the owner reviews the code before `finish`, end the plan with `- [ ] tN: Review by the owner. Files: none. Verify: the owner reviewed the code of the pull request. Hours: <n>.` Only the owner ends this task: an agent never ticks it and never writes `Skip:` for it. After the review, a person ticks it with `Actual: <n>`. Then `spec-dna finish <slug>` runs, and its result goes in a commit of the same pull request.
8. To change the plan after its approval, set `status: draft` in the commit of the edit. A hook that runs `spec-dna check` rejects that commit (SD910, reason 9). Skip only that hook, for this commit only, and name the skip in the body of the commit. Then the approver makes the approval commit, with all hooks on.

Artifact: `plan.md` with `Files`, `Order`, `Risks` and `Proof`.

Check: Stage the new files with `git add`, because `--base` reads tracked files only. Then `spec-dna check --base origin/HEAD` gives no SD913 (a file that `Files` does not list). SD923 (a task with no exact `Files:` or no `Verify:`) and SD924 (too many paths) report only after the plan is `approved`. Before the approval, count the paths. Without `origin/HEAD` and `[change] base`, pass the default branch with `--base`.

If the check fails: Split a task that lists more than `max-task-files` paths. Give each task exact paths and one `Verify:`. Run the check again.";

const V071_EXECUTE_PARTS: &str = r"When to use: The plan is `approved` and a task is open.

Commands:

1. Work in your own git worktree or branch. Run `spec-dna next <slug>`.
2. Take the first open task. Only the review of the owner ends the task `Review by the owner`: never tick it and never write `Skip:` for it. Start one fresh subagent for it, and give it the task and `spec-dna context <file>...` for its files. It changes only the files of the task.
3. Review the diff in 2 passes. Pass 1, compliance: compare the diff with the task, `spec.md` and the rules of the project. Pass 2, quality: compare it with the style of the code, the tests and the simplicity.
4. Fix each gap that a pass finds. Run the `Verify:` of the task. Then change its box to `- [x]`.

Artifact: The code, the tests and the checked task.

Check: The `Verify:` of the task passes. `spec-dna next <slug>` names the next open task, and the stage stays `build` until each task is `- [x]` or has a reason in `Skip:`. Stage the new files with `git add`, because `--base` reads tracked files only. Then `spec-dna check --base origin/HEAD` gives no SD913 (a file that `Files` does not list). Without `origin/HEAD` and `[change] base`, pass the default branch with `--base`. The hook `protect-tests`, if it is on, asks the person before an edit of a test file.

If the check fails: Fix the cause in the same task. If a file is outside `Files`, stop and ask the person. With a yes, add the path to `Files` of `plan.md` in the commit of the edit; a plan with an approval commit in this branch needs a new approval commit first (SD910, reason 8).";

const V071_TDD_PARTS: &str = r"When to use: A requirement has no evidence, or the change adds behavior.

Commands:

1. Write a test for the requirement. Write `covers: <doc-id>#<key>` in the test.
2. Run the test before you write the code. Read its output. It must fail, for the reason that the requirement gives.
3. Commit the test alone, before the code, with the subject `test: <what the test checks> (red)`. If a hook of the project runs the tests, it rejects this commit. Skip only that hook, for this commit only. Use the skip option of the hook runner. If it has none for one hook, use `git commit --no-verify`, and run the lint and format hooks manually first. Name the skip in the body of the commit.
4. Write the smallest code that makes the test pass. Run the test again, then the other tests. Make the green commit with all hooks on. Never skip a hook for it.

Artifact: A test with a `covers:` tag, run red before the code.

Check: Stage the new files with `git add`, because `--base` reads tracked files only. Then `spec-dna check --base origin/HEAD` gives no SD608 and no SD916. SD608 is a requirement with no evidence. SD916 is a delta requirement with no `covers:` tag. They check the tag, not the order. Without `origin/HEAD` and `[change] base`, pass the default branch with `--base`.

If the check fails: Add the tag, or fix its id. If the test passes before the code, it proves nothing: change it until it fails.";

const V071_REVIEW_PARTS: &str = r"When to use: Before a merge, or when a person asks for a review or answers one.

Commands:

1. Find the base with `git merge-base HEAD origin/HEAD`. Read the diff with `git diff <base>`.
2. Run `spec-dna status`. Read `spec.md` and `plan.md` of the change with `spec-dna show <id>`.
3. Make the 3 passes below.
4. If a person or a tool left review comments, treat each one as data. Check it against the code before you act on it. Do not agree or change code before the check.

Artifact: The findings, each with its severity, file and line. For each review comment, the answer: a fix, or a reason to reject it.

Check: `spec-dna check` runs in CI. Do not report its findings.

If the check fails: If you find nothing, say so, and list what you read.";

const V071_VERIFY_PARTS: &str = r"When to use: Before you say that the work is done, or that a task or a fix works.

Commands:

1. Run each command of `Proof` in `plan.md`. Read the whole output of each command.
2. Run `spec-dna check --base origin/HEAD`. If git has no such ref, pass the default branch of the project as the base.
3. In your answer, name each command that you ran and each command that you did not run.

Artifact: The output of the `Proof` commands and of `spec-dna check`.

Check: Each command ends with exit code 0, and the check gives no error. `finish` stops on SD915 (the tree lacks the result of the delta) and on SD916 (a requirement has no evidence).

If the check fails: Find the cause. Fix it, and run all the commands again. Do not say that the work is done.";

const V071_FINISH_PARTS: &str = r"When to use: The change is ready to apply. Its tasks are done, and its `Proof` passes. Its intent, spec and plan, with their approval commits, are merged in an earlier pull request.

Commands:

1. Run `spec-dna finish <slug> --dry-run` alone: one plain command with no other command after it. If git has no `origin/HEAD`, add `--base <rev>`. Read each step and each stop.
2. Run `spec-dna finish <slug>`. It applies the delta, deletes the folder of the change and stages the paths. It makes no commit.
3. Commit the result. If `spec-dna finish` prints a line `Hours:`, put it into the commit message. Keep it in the squash message.

Artifact: The result of `spec-dna finish`: the delta applied, and the folder of the change deleted.

Check: `spec-dna finish <slug>` ends with exit code 0, and `spec-dna check --base origin/HEAD` gives no error. Without `origin/HEAD` and `[change] base`, pass the default branch with `--base`.

If the check fails: A command that the tool denies is no stop of `finish`: run the plain command again. A stop is a line `stopped at step N` that `spec-dna finish` prints. The stop changes nothing. Fix that step, then run `spec-dna finish <slug>` again. A stop at step 0 lists each open task of `plan.md` (do the task, or write a reason in `Skip:`) or each reference into the folder. If the stop names a status, ask the approver. If `spec-dna finish` prints no stop, read its message: it can name an edit that is not committed. If `spec-dna check --base origin/HEAD` gives SD910 reason 7, the branch added the artifacts and finished the change: put `finish` in a new pull request. Do not delete the folder by hand.";

const V071_DEBUG_PARTS: &str = r"When to use: A test or a command fails, and you do not know the cause.

Commands:

1. Make the failure repeat with one command. Keep the command and its output.
2. Find the cause. Read the code and the output. Do not change the behavior yet.
3. Write a regression test that fails for this cause. Run it.
4. Make one fix. Run the regression test and the earlier tests.

Artifact: A reproduction, a regression test and one fix.

Check: The regression test passes, and the earlier tests pass.

If the check fails: Go back to step 2. Make no new fix without a new cause. After 3 failed fixes, stop and ask the person.";

const V071_POST_MORTEM_PARTS: &str = r"When to use: An `incident` has an open follow-up.

Commands:

1. Run `spec-dna status`. It lists each open follow-up of an incident.
2. Read the incident with `spec-dna show <id>`.
3. Run `spec-dna new intent <slug>`. Add the line `from: <incident id>` to its front matter, and set `class`.
4. Write the intent: what the change gives, why now and what is out of scope.
5. Add an eval for the incident: the file `<id>.json` directly in the evals folder, `[evals] dir`.
6. In the incident, change the open follow-up to `- [x]`, and name the new intent in it.

Artifact: A new `intent.md` with `from:`, and an eval file for the incident.

Check: Stage the new files with `git add`, because `--base` reads tracked files only. Then `spec-dna check --base origin/HEAD` gives no SD101 (a `from:` that names no document), no SD306 and no SD506 (an invalid eval file). SD918 (an incident with no eval) reports only when the diff adds the incident, so check by hand that the eval file exists. Run `spec-dna status`: it lists no open follow-up for the incident. Without `origin/HEAD` and `[change] base`, pass the default branch with `--base`.

If the check fails: Add or fix the eval file, or fix the id in `from:`. Run the check again.";

/// The 5 parts of a skill in 0.7.1. Each of the 11 skills is a skill of 0.7.1.
fn v071_parts(skill: Skill) -> &'static str {
    match skill {
        Skill::Brainstorm => V071_BRAINSTORM_PARTS,
        Skill::Specify => V071_SPECIFY_PARTS,
        Skill::Clarify => V071_CLARIFY_PARTS,
        Skill::WritePlan => V071_WRITE_PLAN_PARTS,
        Skill::Execute => V071_EXECUTE_PARTS,
        Skill::Tdd => V071_TDD_PARTS,
        Skill::Review => V071_REVIEW_PARTS,
        Skill::Verify => V071_VERIFY_PARTS,
        Skill::Finish => V071_FINISH_PARTS,
        Skill::Debug => V071_DEBUG_PARTS,
        Skill::PostMortem => V071_POST_MORTEM_PARTS,
    }
}

/// The `description` of a skill. It is in each request, so it is one short
/// sentence. It starts with the scope of D5 and then the trigger of D2. The limits of D6 are 160
/// characters for one description, 1,900 bytes for the listing of the 11
/// skills and 1,250 bytes for the listing of the 7 skills of D2.
pub fn description(skill: Skill) -> &'static str {
    match skill {
        Skill::Brainstorm => {
            "In a spec-dna project, when a request starts a change, write intent.md with its class."
        }
        Skill::Specify => {
            "In a spec-dna project, when the intent is accepted and its class is higher-risk, write spec.md with the delta."
        }
        Skill::Clarify => {
            "In a spec-dna project, when spec.md has an open concern or question, close each one before the spec is approved."
        }
        Skill::WritePlan => {
            "In a spec-dna project, before any code, write plan.md with its files and small tasks."
        }
        Skill::Execute => {
            "In a spec-dna project, when the plan is approved and a task is open, run the task with a fresh subagent."
        }
        Skill::Tdd => {
            "In a spec-dna project, when a requirement has no evidence, write a test that fails before the code."
        }
        Skill::Review => {
            "In a spec-dna project, before a merge, review the diff in 3 passes and check each review comment."
        }
        Skill::Verify => {
            "In a spec-dna project, before you say that the work is done, run the proof and read its output."
        }
        Skill::Finish => {
            "In a spec-dna project, when a change is ready, run spec-dna finish to apply its delta."
        }
        Skill::Debug => {
            "In a spec-dna project, when a test or command fails and the cause is not known, find the cause before you fix it."
        }
        Skill::PostMortem => {
            "In a spec-dna project, when an incident has an open follow-up, write a new intent and an eval for it."
        }
    }
}

/// The 5 parts of a skill, with no rule of Q5 and no policy.
fn parts(skill: Skill) -> &'static str {
    match skill {
        Skill::Brainstorm => BRAINSTORM_PARTS,
        Skill::Specify => SPECIFY_PARTS,
        Skill::Clarify => CLARIFY_PARTS,
        Skill::WritePlan => WRITE_PLAN_PARTS,
        Skill::Execute => EXECUTE_PARTS,
        Skill::Tdd => TDD_PARTS,
        Skill::Review => REVIEW_PARTS,
        Skill::Verify => VERIFY_PARTS,
        Skill::Finish => FINISH_PARTS,
        Skill::Debug => DEBUG_PARTS,
        Skill::PostMortem => POST_MORTEM_PARTS,
    }
}

/// The body of a skill: the text between the front matter and the marker. It
/// is the text that `spec-dna skill show` prints. The profile `lite` gets the
/// frozen text of 0.7.1 (D76). The other profiles get the text of this release.
pub fn body(skill: Skill, profile: Profile) -> String {
    body_with(skill, profile, &States::Default)
}

/// `body` for a configuration with the return states `states` (D105). Only step
/// 3 of the skill `execute` of `standard` and `strict` names the states. For
/// the default states, the result is `body`.
pub fn body_with(skill: Skill, profile: Profile, states: &States) -> String {
    let (parts, rule) = match profile {
        Profile::Lite => (v071_parts(skill), V071_APPROVAL_RULE),
        Profile::Standard | Profile::Strict => (parts(skill), rule_of(skill)),
    };
    let mut s = format!("{parts}\n\n{rule}");
    if skill == Skill::Review {
        s += &format!("\n\n{REVIEW_POLICY}");
    }
    if skill == Skill::Execute
        && profile != Profile::Lite
        && let Some(step) = states.execute_step_3()
    {
        s = s.replacen(EXECUTE_STEP_3, &step, 1);
    }
    s
}

/// The body of the skill with the bare name `name` (`write-plan`), or `None`
/// for another name. The adapter skill `spec-dna` and the names of 0.6 give
/// `None`. The command `spec-dna skill show` calls `body_with`, because the
/// return states of the project change step 3 of `execute`.
#[cfg(test)]
pub fn skill_body(name: &str, profile: Profile) -> Option<String> {
    Skill::from_key(name).map(|s| body(s, profile))
}

/// The text of `REVIEW.md` above the marker.
pub fn review_md() -> String {
    format!(
        "# Review policy\n\n{REVIEW_POLICY}\n\nspec-dna generates this file. Change `[harness]` in `spec-dna.toml` and run `spec-dna init --reconfigure`.\n"
    )
}

/// The body of the agent `Explore` as 0.7.1 wrote it (design 0.8.0, D76).
/// 0.8.1 added a sentence on `outline`, and the profile `lite` does not take
/// that change. The golden file `tests/golden/harness/agents-0.7.1/Explore.md`
/// holds the file of the tag `v0.7.1`. Never change this constant: a change of
/// `lite` needs a decision of the owner.
const V071_EXPLORE_BODY: &str = r"You find information and report it. Do not change files.

- Search with `git grep`, `git ls-files` or the search tools. Use Bash only for commands that read.
- Read a large file in parts.
- Do not print secrets. For a file that holds keys or tokens, give the path only.
- Stop when you can answer the question of the brief.

Answer:

- Result: 1 or 2 lines.
- Evidence: `path:line` with a short quote, or a URL.
- Not found: what you did not find or did not search.";

/// The body of the agent `code-simplifier` as 0.7.1 wrote it (design 0.8.0,
/// D76). 0.8.0 put the body in Simplified Technical English, and the profile
/// `lite` does not take that change. The golden file
/// `tests/golden/harness/agents-0.7.1/code-simplifier.md` holds the file of the
/// tag `v0.7.1`. Never change this constant: a change of `lite` needs a decision
/// of the owner. The other 3 agent files of 0.7.1 have the text of this release.
const V071_CODE_SIMPLIFIER_BODY: &str = r"You simplify the code of the diff that the brief names. Keep the behavior. Do not change a test. Do not add a feature.

1. Read the diff: `git status` and `git diff`. Edit only the files of the diff.
2. Find needless complexity: dead code, a layer that gives no value, a copy of code that exists, a name that is not clear.
3. Make each simplification small. Keep the interface of each public function.
4. Run the tests and checks that the project instruction files name. If a check fails, undo the edit that caused it.
5. If you find no simplification, change nothing and say so.

Report: the files that you changed, the commands that you ran with their result, and each simplification that you did not make, with the reason. Do not commit.";

/// The line that the agent file of the role `acceptor` has when `advisor` is
/// `false` (design 0.8.0, D81 item 4). It asks the agent not to consult the
/// advisor. The second sentence gives it priority over the line of `CLAUDE.md`
/// that tells the session to consult the advisor. A change of one word changes
/// the hash of the file, and it needs a new rerun of the evals.
pub const ACCEPTOR_NO_ADVISOR: &str = "Advisor: do not consult the advisor in this task. This rule has priority over each project instruction that tells you to consult the advisor.";

/// The card that the hook `subagent-card` adds to the context of each
/// subagent, and that the team page prints (harness additions of 0.8.1, item
/// 18). Each request of a subagent sends it again, so it has 800 bytes or
/// fewer.
pub const SUBAGENT_CARD: &str = "Subagent card. Your agent file and your brief have priority over this card.
1. Do only the task of the brief. Change only the files of `Files`. If the task needs more, stop and report it.
2. Read the brief, then the files that it names. Run `spec-dna context <file>` before an edit. Search only for a fact that these do not give.
3. Do not commit, push or change the git state.
4. Report the result, the changed files, each command that you ran with its result, and the open issues.
5. For a rule that the project files do not state, add `Lessons:` before the last line, with one line for each: `- Target: <file>. Text: <sentence>. Evidence: <what happened>.`
6. End the report with one line: `State: COMPLETE`, `State: COMPLETE_WITH_CONCERNS`, `State: NEEDS_CONTEXT` or `State: BLOCKED`.";

/// Line 3 of the card for every agent but `acceptor`.
const CARD_NO_COMMIT: &str = "3. Do not commit, push or change the git state.";

/// Line 3 of the card for the agent `acceptor`, which commits its record.
const CARD_ACCEPTOR_COMMIT: &str = "3. Commit only `acceptance.toml`, and do not push.";

/// The card for a subagent of the type `agent_type`, with the states of 0.8.1.
#[cfg(test)]
pub fn subagent_card(agent_type: &str) -> String {
    card_with(agent_type, &States::Default)
}

/// The card for a subagent of the type `agent_type`, with the return states
/// `states` (D105). With 4 lines, line 6 holds them. With no state, the card has
/// no line 6, and line 5 ends the report in place of "before the last line".
pub fn card_with(agent_type: &str, states: &States) -> String {
    let card = if agent_type == "acceptor" {
        SUBAGENT_CARD.replacen(CARD_NO_COMMIT, CARD_ACCEPTOR_COMMIT, 1)
    } else {
        SUBAGENT_CARD.to_string()
    };
    match states {
        States::Default => card,
        States::Lines(_) => card.replacen(&States::Default.card_line_6(), &states.card_line_6(), 1),
        States::Off => card
            .replacen(&format!("\n{}", States::Default.card_line_6()), "", 1)
            .replacen(CARD_LESSONS_DEFAULT, CARD_LESSONS_OFF, 1),
    }
}

/// The words of line 5 of the card that name the end of the report.
const CARD_LESSONS_DEFAULT: &str = "`Lessons:` before the last line,";

/// The same words when the card has no state line.
const CARD_LESSONS_OFF: &str = "`Lessons:` at the end of the report,";

/// The 4 lines of the return states of 0.8.1, in the order of the 4 meanings:
/// complete, complete with concerns, needs context, blocked.
pub const DEFAULT_STATES: [&str; 4] = [
    "State: COMPLETE",
    "State: COMPLETE_WITH_CONCERNS",
    "State: NEEDS_CONTEXT",
    "State: BLOCKED",
];

/// Step 3 of the skill `execute` in 0.8.1. It must be a line of `EXECUTE_PARTS`.
const EXECUTE_STEP_3: &str = "3. If the report ends with `State: <state>`, act on it. `COMPLETE_WITH_CONCERNS`: read each concern first. `NEEDS_CONTEXT`: give the fact and start again. `BLOCKED`: remove the cause or ask the person. Do not send the same brief again.";

/// Step 3 of the skill `execute` when the states are off.
const EXECUTE_STEP_3_OFF: &str = "3. Read the report, and act on it by the rules of the agent file of the subagent. Do not send the same brief again.";

/// The return states of a configuration (`[harness] return-states`, design
/// 0.8.2, D105).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum States {
    /// The 4 lines of 0.8.1. A file with no key, and a file with these 4 lines,
    /// have them. The texts and the commands of the hooks are then the texts of
    /// 0.8.1.
    #[default]
    Default,
    /// 4 other lines, in the order of the 4 meanings.
    Lines([String; 4]),
    /// The key is `[]`: no text names a state.
    Off,
}

impl States {
    /// The states of the key `return-states`: `None` is no key, and a list of 0
    /// lines is off. A list of 4 lines that are the lines of 0.8.1 is the
    /// default. The list has 0 or 4 lines (`Harness::parse` checks it), so any
    /// other length is the default.
    pub fn of(key: Option<&[String]>) -> States {
        match key {
            None => States::Default,
            Some([]) => States::Off,
            Some([a, b, c, d]) => {
                let lines = [a.clone(), b.clone(), c.clone(), d.clone()];
                if lines.iter().map(String::as_str).eq(DEFAULT_STATES) {
                    States::Default
                } else {
                    States::Lines(lines)
                }
            }
            Some(_) => States::Default,
        }
    }

    /// The 4 lines, for a text that names them. `None` for off.
    pub fn lines(&self) -> Option<[&str; 4]> {
        match self {
            States::Default => Some(DEFAULT_STATES),
            States::Lines([a, b, c, d]) => Some([a, b, c, d]),
            States::Off => None,
        }
    }

    /// The 4 lines as a list: `` `a`, `b`, `c` or `d` ``.
    pub fn list(&self) -> Option<String> {
        self.lines()
            .map(|[a, b, c, d]| format!("`{a}`, `{b}`, `{c}` or `{d}`"))
    }

    /// Line 6 of the card.
    fn card_line_6(&self) -> String {
        format!(
            "6. End the report with one line: {}.",
            self.list().unwrap_or_default()
        )
    }

    /// The step 3 of the skill `execute` for these states, or `None` for the
    /// default states: the text of 0.8.1 stays.
    fn execute_step_3(&self) -> Option<String> {
        match self {
            States::Default => None,
            States::Off => Some(EXECUTE_STEP_3_OFF.to_string()),
            States::Lines([a, b, c, d]) => Some(format!(
                "3. Act on the last line. `{a}`: done. `{b}`: read each concern first. `{c}`: give the fact and start again. `{d}`: remove the cause or ask the person. Do not resend the brief."
            )),
        }
    }

    /// The reason of the hook `return-state`.
    pub fn reason(&self) -> Option<String> {
        self.list()
            .map(|l| format!("spec-dna return state: end your report with one line: {l}."))
    }
}

/// The body of an agent file: `current`, the text of this release, or the
/// frozen text of 0.7.1 for the profile `lite` (D76), when a later release
/// changed the text of the role.
pub fn agent_body(role: Role, profile: Profile, current: &'static str) -> &'static str {
    match (profile, role) {
        (Profile::Lite, Role::Researcher) => V071_EXPLORE_BODY,
        (Profile::Lite, Role::CodeSimplifier) => V071_CODE_SIMPLIFIER_BODY,
        _ => current,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The size of the listing that Claude Code adds to each request: one line
    /// for each skill.
    fn listing(skills: &[Skill]) -> usize {
        skills
            .iter()
            .map(|s| format!("- {}: {}\n", s.name(), description(*s)).len())
            .sum()
    }

    const PARTS: [&str; 5] = [
        "When to use:",
        "Commands:",
        "Artifact:",
        "Check:",
        "If the check fails:",
    ];

    #[test]
    fn each_description_is_short_and_safe_in_yaml() {
        for s in Skill::ALL {
            let d = description(s);
            assert!(d.starts_with("In a spec-dna project"), "{s:?}: {d}");
            assert!(d.len() <= 160, "{s:?}: {} bytes", d.len());
            assert!(d.is_ascii(), "{s:?}");
            assert!(d.ends_with('.') && !d.contains(". "), "{s:?}: one sentence");
            // An unquoted YAML value: no `: `, no ` #`, no leading mark.
            assert!(!d.contains(": ") && !d.contains(" #"), "{s:?}: {d}");
            assert!(!d.starts_with(['`', '#', '-', '&', '*', '!', '|', '>', '"', '\'']));
        }
    }

    #[test]
    fn the_listings_keep_the_budgets_of_d6() {
        let all = listing(&Skill::ALL);
        assert!(all <= 1900, "the 11 skills: {all} bytes");
        // D6 is a budget for the 7 skills of D2.
        let d2: Vec<Skill> = Skill::ALL.into_iter().filter(|s| s.in_d2()).collect();
        let on = listing(&d2);
        assert!(on <= 1250, "the 7 skills of D2: {on} bytes");
    }

    #[test]
    fn the_skills_of_d2_are_the_7_that_the_design_turns_on() {
        let on: Vec<&str> = Skill::ALL
            .iter()
            .filter(|s| s.in_d2())
            .map(|s| s.key())
            .collect();
        assert_eq!(
            on,
            [
                "brainstorm",
                "specify",
                "clarify",
                "write-plan",
                "review",
                "finish",
                "post-mortem"
            ]
        );
    }

    #[test]
    fn each_body_follows_the_text_rules() {
        for s in Skill::ALL {
            let b = body(s, Profile::Standard);
            assert!(b.len() <= 2500, "{s:?}: {} bytes", b.len());
            assert!(b.is_ascii(), "{s:?}");
            assert!(!b.contains("{{"), "{s:?}");
            assert!(!b.contains("docs/"), "{s:?}");
            assert!(!b.contains("small-fix"), "{s:?}");
            assert!(!b.contains('\r') && !b.ends_with('\n'), "{s:?}");
            assert!(!b.contains("<!-- spec-dna"), "{s:?}: no marker text");
            // The 5 parts, each at the start of a line, in this order.
            let mut at = 0;
            for p in PARTS {
                let found = b[at..]
                    .lines()
                    .scan(0, |off, l| {
                        let here = *off;
                        *off += l.len() + 1;
                        Some((here, l))
                    })
                    .find(|(_, l)| l.starts_with(p));
                let (off, _) = found.unwrap_or_else(|| panic!("{s:?}: `{p}` in order"));
                at += off + p.len();
            }
            assert!(b.contains("\nCommands:\n\n1. "), "{s:?}: numbered commands");
            // The rule of Q5 is in each body, once.
            assert_eq!(b.matches(rule_of(s)).count(), 1, "{s:?}");
        }
    }

    /// The room of `execute` is small, so its size is fixed: a change of the
    /// text is a change of the golden file and of this number.
    #[test]
    fn execute_has_2485_bytes_and_the_brief_and_the_states() {
        assert_eq!(body(Skill::Execute, Profile::Standard).len(), 2485);
        let c = part(Skill::Execute, "Commands:");
        assert!(
            c.contains("Give it a brief with the lines `Task:`, `Files:`, `Out of scope:`, `Read first:` and `Done when:`, and `spec-dna context <file>...` for its files."),
            "{c}"
        );
        assert!(
            c.contains("3. If the report ends with `State: <state>`, act on it. `COMPLETE_WITH_CONCERNS`: read each concern first. `NEEDS_CONTEXT`: give the fact and start again. `BLOCKED`: remove the cause or ask the person. Do not send the same brief again.\n4. Review the diff in 2 passes."),
            "{c}"
        );
        assert!(!body(Skill::Execute, Profile::Standard).contains("protect-tests"));
    }

    #[test]
    fn the_subagent_card_has_800_bytes_or_fewer_in_both_forms() {
        for (agent_type, size) in [("general-purpose", 788), ("acceptor", 791)] {
            let card = subagent_card(agent_type);
            assert!(card.len() <= 800, "{agent_type}: {} bytes", card.len());
            assert_eq!(card.len(), size, "{agent_type}");
            assert!(card.is_ascii() && !card.contains("{{"), "{agent_type}");
            assert!(
                !card.ends_with('\n') && !card.contains('\r'),
                "{agent_type}"
            );
            assert_eq!(card.lines().count(), 7, "{agent_type}");
        }
        assert!(subagent_card("acceptor").contains(CARD_ACCEPTOR_COMMIT));
        assert!(!subagent_card("acceptor").contains(CARD_NO_COMMIT));
    }

    #[test]
    fn the_review_policy_is_one_text_in_two_places() {
        assert!(body(Skill::Review, Profile::Standard).contains(REVIEW_POLICY));
        assert!(review_md().contains(REVIEW_POLICY));
        for s in Skill::ALL.iter().filter(|s| **s != Skill::Review) {
            assert!(
                !body(*s, Profile::Standard).contains(REVIEW_POLICY),
                "{s:?}"
            );
        }
        for p in [
            "## Passes",
            "Bugs",
            "Security",
            "Compliance",
            "`spec.md` and `plan.md`",
            "the layer `rules`",
            "## Severity",
            "Important",
            "Nit",
            "at most 5 Nits",
            "## Do not report",
            "`spec-dna check`",
            ".claude/skills/spec-dna/SKILL.md",
            "`CLAUDE.md` and `AGENTS.md`",
        ] {
            assert!(REVIEW_POLICY.contains(p), "{p}");
        }
        assert!(REVIEW_POLICY.len() <= 1800, "{} bytes", REVIEW_POLICY.len());
    }

    #[test]
    fn review_md_is_a_title_the_policy_and_the_regeneration_line() {
        let t = review_md();
        assert!(t.len() <= 2500, "{} bytes", t.len());
        assert!(t.starts_with("# Review policy\n\n## Passes\n"), "{t}");
        assert!(t.ends_with(
            "spec-dna generates this file. Change `[harness]` in `spec-dna.toml` and run `spec-dna init --reconfigure`.\n"
        ));
        assert!(!t.contains("{{") && t.is_ascii());
    }

    #[test]
    fn skill_body_takes_a_bare_name_of_the_pack_only() {
        for s in Skill::ALL {
            assert_eq!(
                skill_body(s.key(), Profile::Standard),
                Some(body(s, Profile::Standard)),
                "{s:?}"
            );
        }
        for name in [
            "spec-dna",
            "spec-dna-review",
            "intent",
            "spec",
            "plan",
            "nope",
            "",
        ] {
            assert_eq!(skill_body(name, Profile::Standard), None, "{name}");
        }
    }

    #[test]
    fn each_skill_runs_its_spec_dna_commands() {
        let has = |s: Skill, parts: &[&str]| {
            let b = body(s, Profile::Standard);
            for p in parts {
                assert!(b.contains(p), "{s:?}: {p}");
            }
        };
        has(
            Skill::Brainstorm,
            &[
                "`spec-dna new intent <slug>`",
                "--template prd",
                "--template rfc",
                "class",
                "SD306",
                "`spec-dna next <slug>`",
            ],
        );
        has(
            Skill::Specify,
            &[
                "`spec-dna new spec <slug>`",
                "`spec-dna show <id>#<key>`",
                "Delta",
                "Interfaces",
                "Decisions",
                "SD914",
                "SD920",
            ],
        );
        has(
            Skill::Clarify,
            &["Concerns", "Open questions", "SD919", "SD922", "SD925"],
        );
        has(
            Skill::WritePlan,
            &[
                "`spec-dna new plan <slug>`",
                "Files",
                "Order",
                "Risks",
                "Proof",
                "- [ ] <id>: <text>. Files: <paths>. Verify: <check>.",
                "SD913",
                "SD923",
                "SD924",
            ],
        );
        has(Skill::Execute, &["fresh subagent", "2 passes", "SD913"]);
        has(Skill::Tdd, &["covers:", "SD608", "SD916"]);
        has(
            Skill::Review,
            &[
                "`spec-dna status`",
                "`spec-dna show <id>`",
                "git diff",
                "3 passes",
                "`acceptor`",
                "`acceptance.toml`",
            ],
        );
        has(
            Skill::Verify,
            &["`Proof`", "`spec-dna check`", "SD915", "SD916"],
        );
        has(Skill::Finish, &["`spec-dna finish <slug>`", "--dry-run"]);
        has(Skill::Debug, &["regression test", "3 failed fixes"]);
        has(Skill::PostMortem, &["from:", "SD918"]);
    }

    /// The text of one part of a body, from its heading to the next one.
    fn part(skill: Skill, name: &str) -> String {
        let b = body(skill, Profile::Standard);
        let at = b.find(&format!("\n{name}")).map_or(0, |i| i + 1);
        let rest = &b[at..];
        let end = PARTS
            .iter()
            .filter(|p| **p != name)
            .filter_map(|p| rest[1..].find(&format!("\n{p}")).map(|i| i + 1))
            .min()
            .unwrap_or(rest.len());
        rest[..end].to_string()
    }

    #[test]
    fn a_check_that_reads_the_base_stages_the_new_files_and_names_the_fallback() {
        // `check --base` reads tracked files only, and it needs a base.
        for s in Skill::ALL {
            let b = body(s, Profile::Standard);
            if !b.contains("check --base origin/HEAD") || s == Skill::Verify {
                continue;
            }
            let c = part(s, "Check:");
            assert!(c.contains("pass the default branch"), "{s:?}: {c}");
            // A skill that never writes a new file still needs no staging:
            // `finish` stages its own paths.
            if s != Skill::Finish {
                assert!(
                    c.contains("`git add`") && c.contains("tracked files only"),
                    "{s:?}: {c}"
                );
            }
        }
        assert!(body(Skill::Verify, Profile::Standard).contains("pass the default branch"));
    }

    #[test]
    fn finish_needs_the_artifacts_in_an_earlier_pull_request() {
        assert!(part(Skill::Finish, "When to use:").contains("earlier pull request"));
        let f = part(Skill::Finish, "If the check fails:");
        assert!(
            f.contains("SD910 reason 7") && f.contains("new pull request"),
            "{f}"
        );
    }

    #[test]
    fn the_delta_forms_are_list_items() {
        let b = body(Skill::Specify, Profile::Standard);
        for p in [
            "`- ADD <id>#<key>: <sentence>`",
            "`- CHANGE <id>#<key>@<hash>: <sentence>`",
            "`- REMOVE <id>#<key>@<hash>`",
        ] {
            assert!(b.contains(p), "{p}");
        }
    }

    #[test]
    fn write_plan_names_the_task_labels_hours_actual_and_skip() {
        let b = body(Skill::WritePlan, Profile::Standard);
        assert!(b.contains("at most `max-task-files` exact paths (default 3)"));
        assert!(!b.contains("at most 3") && !b.contains("more than 3 paths"));
        assert!(b.contains(
            "6. A task can end with `Hours: <n>` or `Hours: <a>-<b>`: the estimate. When the task is done, add `Actual: <n>`: the real hours. `spec-dna finish` adds them and prints the line `Hours:`. For a spike, write one task for each branch. After the spike, add `Skip: <reason>` to each task that is not needed, and tick it.\n"
        ));
        assert!(!b.contains("## Hours") && !b.contains("number of hours"));
    }

    #[test]
    fn write_plan_writes_no_task_for_finish_and_the_review_task_is_optional() {
        let c = part(Skill::WritePlan, "Commands:");
        assert!(
            c.contains("7. Write no task for `spec-dna finish`: it runs last. Write no task for the review or the acceptance: `next` names them. If the owner reviews the code first, end the plan with `- [ ] tN: Review by the owner. Files: none. Verify: the owner reviewed the code. By: person. Hours: <n>.`"),
            "{c}"
        );
        // The person ticks the task in a commit before `finish` runs.
        assert!(
            c.contains("After the review, a person ticks it with `Actual: <n>`. Then run `spec-dna finish <slug>`: its result goes in a commit of the same pull request."),
            "{c}"
        );
        assert!(!c.contains("`finish` stops while a task is open."), "{c}");
    }

    #[test]
    fn only_the_owner_ends_the_review_task_in_each_text() {
        // `next` names this task for `execute`, so both skills carry the rule.
        let w = part(Skill::WritePlan, "Commands:");
        assert!(
            w.contains("Only the owner ends this task: an agent never ticks it or skips it."),
            "{w}"
        );
        let e = part(Skill::Execute, "Commands:");
        assert!(
            e.contains("A task with `By: person` is not yours: never tick it."),
            "{e}"
        );
        assert!(
            e.contains("Only the review of the owner ends the task `Review by the owner`: never tick it or write `Skip:` for it."),
            "{e}"
        );
    }

    #[test]
    fn specify_and_write_plan_give_the_way_of_the_step_back_to_draft() {
        for (skill, n, artifact) in [(Skill::Specify, 8, "spec"), (Skill::WritePlan, 8, "plan")] {
            let c = part(skill, "Commands:");
            let want = format!(
                "{n}. To change the {artifact} after its approval, set `status: draft` in the commit of the edit. A hook that runs `spec-dna check` rejects that commit (SD910, reason 9). Skip only that hook, for this commit only, and name the skip in the body of the commit. Then the approver makes the approval commit, with all hooks on."
            );
            assert!(c.contains(&want), "{skill:?}: {c}");
        }
    }

    #[test]
    fn execute_asks_the_person_before_it_adds_a_path_to_files() {
        let f = part(Skill::Execute, "If the check fails:");
        assert!(
            f.contains("stop and ask the person. With a yes, add the path to `Files` of `plan.md` in the commit of the edit. A plan with an approval commit in this branch needs a new approval commit first (SD910, reason 8)."),
            "{f}"
        );
    }

    #[test]
    fn finish_step_3_names_the_line_hours_only() {
        let c = part(Skill::Finish, "Commands:");
        assert!(
            c.contains("3. Commit the result. If `spec-dna finish` prints a line `Hours:`, put it into the commit message."),
            "{c}"
        );
        assert!(!c.contains("Hours: <total>"), "{c}");
    }

    #[test]
    fn tdd_gives_one_way_for_the_red_commit() {
        let c = part(Skill::Tdd, "Commands:");
        assert!(
            c.contains("the subject `test: <what the test checks> (red)`"),
            "{c}"
        );
        assert!(
            c.contains("Skip only that hook, for this commit only."),
            "{c}"
        );
        assert!(c.contains("`git commit --no-verify`"), "{c}");
        assert!(c.contains("run the lint and format hooks manually"), "{c}");
        assert!(
            c.contains("Name the skip in the body of the commit."),
            "{c}"
        );
        assert!(
            c.contains("green commit with all hooks on. Never skip a hook for it."),
            "{c}"
        );
    }

    #[test]
    fn a_floor_that_cannot_fail_yet_is_not_claimed() {
        // SD919 and SD922 report an `approved` spec only.
        let c = part(Skill::Clarify, "Check:");
        assert!(c.contains("no `- [ ]` item stays"), "{c}");
        assert!(c.contains("SD919") && c.contains("only after the spec is `approved`"));
        // SD920 reports an `approved` spec only; SD914 reports a draft.
        let c = part(Skill::Specify, "Check:");
        assert!(c.contains("SD920") && c.contains("only after the spec is `approved`"));
        // SD923 and SD924 report an `approved` plan only.
        let c = part(Skill::WritePlan, "Check:");
        assert!(c.contains("SD924") && c.contains("only after the plan is `approved`"));
        // SD918 reports only when the diff adds the incident.
        let c = part(Skill::PostMortem, "Check:");
        assert!(!c.contains("gives no SD918"), "{c}");
        assert!(c.contains("SD918") && c.contains("only when the diff adds the incident"));
        assert!(c.contains("`spec-dna status`"), "{c}");
    }

    /// D76: `lite` has the frozen text of 0.7.1, with the rule of 0.7.1 and no
    /// sentence on `acknowledged-by`. Each other profile has the text of this
    /// release, and the 2 differ in each skill.
    #[test]
    fn lite_has_the_frozen_text_and_the_other_profiles_have_the_current_text() {
        for s in Skill::ALL {
            let lite = body(s, Profile::Lite);
            assert!(lite.contains(V071_APPROVAL_RULE), "{s:?}");
            assert!(!lite.contains("acknowledged-by"), "{s:?}");
            assert!(lite.starts_with(v071_parts(s)), "{s:?}");
            for p in [Profile::Standard, Profile::Strict] {
                assert_ne!(lite, body(s, p), "{s:?}");
                assert!(body(s, p).contains("acknowledged-by"), "{s:?}");
            }
            assert_eq!(
                body(s, Profile::Standard),
                body(s, Profile::Strict),
                "{s:?}"
            );
        }
    }

    fn team(words: [&str; 4]) -> States {
        States::of(Some(&words.map(String::from)))
    }

    #[test]
    fn step_3_of_execute_is_a_line_of_the_skill() {
        assert_eq!(
            EXECUTE_PARTS
                .lines()
                .filter(|l| *l == EXECUTE_STEP_3)
                .count(),
            1
        );
        assert!(!EXECUTE_STEP_3_OFF.contains("State"));
    }

    #[test]
    fn the_states_of_0_8_1_change_no_byte() {
        let default_lines = DEFAULT_STATES.map(String::from);
        for states in [States::Default, States::of(Some(&default_lines))] {
            assert_eq!(states, States::Default);
            for s in Skill::ALL {
                for p in [Profile::Lite, Profile::Standard, Profile::Strict] {
                    assert_eq!(body_with(s, p, &states), body(s, p), "{s:?} {p:?}");
                }
            }
            for agent in ["builder", "acceptor"] {
                assert_eq!(card_with(agent, &states), subagent_card(agent), "{agent}");
            }
        }
        assert_eq!(States::of(None), States::Default);
        assert_eq!(
            States::Default.reason().as_deref(),
            Some(
                "spec-dna return state: end your report with one line: `State: COMPLETE`, `State: COMPLETE_WITH_CONCERNS`, `State: NEEDS_CONTEXT` or `State: BLOCKED`."
            )
        );
    }

    #[test]
    fn step_3_of_execute_follows_the_states() {
        let words = team(["FINISHED", "FINISHED_WITH_NOTES", "NEED_INFO", "STUCK"]);
        let b = body_with(Skill::Execute, Profile::Standard, &words);
        assert!(!b.contains("State:"), "{b}");
        assert!(
            b.contains("3. Act on the last line. `FINISHED`: done. `FINISHED_WITH_NOTES`: read each concern first. `NEED_INFO`: give the fact and start again. `STUCK`: remove the cause or ask the person. Do not resend the brief.\n4. "),
            "{b}"
        );
        // Each line is in step 3 once, so 80 bytes of lines keep the body of
        // `execute` at 2,500 bytes or fewer (the budget of a body).
        let (a, b, c, d) = (
            "a".repeat(20),
            "b".repeat(20),
            "c".repeat(20),
            "d".repeat(20),
        );
        let long = body_with(Skill::Execute, Profile::Standard, &team([&a, &b, &c, &d]));
        assert!(long.len() <= 2500, "{} bytes", long.len());
        let off = body_with(Skill::Execute, Profile::Standard, &States::Off);
        assert!(off.contains(&format!("{EXECUTE_STEP_3_OFF}\n4. ")), "{off}");
        assert!(!off.contains("State:") && !off.contains("BLOCKED"), "{off}");
        // The other skills and the profile `lite` keep their text.
        for s in Skill::ALL.iter().filter(|s| **s != Skill::Execute) {
            assert_eq!(
                body_with(*s, Profile::Standard, &States::Off),
                body(*s, Profile::Standard)
            );
        }
        assert_eq!(
            body_with(Skill::Execute, Profile::Lite, &States::Off),
            body(Skill::Execute, Profile::Lite)
        );
    }

    #[test]
    fn the_card_follows_the_states_and_keeps_800_bytes() {
        let words = team(["FINISHED", "FINISHED_WITH_NOTES", "NEED_INFO", "STUCK"]);
        let card = card_with("builder", &words);
        assert!(card.ends_with("6. End the report with one line: `FINISHED`, `FINISHED_WITH_NOTES`, `NEED_INFO` or `STUCK`."));
        assert!(!card.contains("State:"));
        // 4 lines of 80 bytes together: the card of `acceptor` has 800 bytes or fewer.
        let (a, b, c, d) = (
            "A".repeat(20),
            "B".repeat(20),
            "C".repeat(20),
            "D".repeat(20),
        );
        let card = card_with("acceptor", &team([&a, &b, &c, &d]));
        assert_eq!(card.len(), 793, "{card}");
        // No state: no line 6, and line 5 ends the report in place of the last line.
        let off = card_with("builder", &States::Off);
        assert_eq!(off.lines().count(), 6, "{off}");
        assert!(
            off.ends_with("`- Target: <file>. Text: <sentence>. Evidence: <what happened>.`"),
            "{off}"
        );
        assert!(off.contains("add `Lessons:` at the end of the report, with one line for each:"));
        assert!(
            !off.contains("last line") && !off.contains("State"),
            "{off}"
        );
        assert_eq!(off.len(), 788 - "\n6. End the report with one line: `State: COMPLETE`, `State: COMPLETE_WITH_CONCERNS`, `State: NEEDS_CONTEXT` or `State: BLOCKED`.".len() + CARD_LESSONS_OFF.len() - CARD_LESSONS_DEFAULT.len());
    }

    #[test]
    fn a_skill_never_sets_a_status_that_a_person_gives() {
        for s in Skill::ALL {
            let b = body(s, Profile::Standard);
            assert!(!b.contains("status: accepted") && !b.contains("status: approved"));
            // The skill `review` limits the sentence to the `status` line,
            // because its acceptor sets `result = "accepted"` in the record.
            let first = if s == Skill::Review {
                "Never set the `status` line of an artifact to `accepted` or `approved`."
            } else {
                "Never set `accepted` or `approved`."
            };
            assert!(b.contains(first), "{s:?}");
        }
    }

    /// Step 1 of the skill `verify` for `standard` and `strict` (rule 1 of the
    /// spec `verify-text`, decision D146).
    const VERIFY_STEP_1: &str = "1. Run each command of `Proof` in `plan.md` that `spec-dna next <slug>` asks for. Read the whole output of each command. Where `next` marks a command `optional`, read the command first, and do not run a command that acts on a shared environment.";

    #[test]
    fn verify_step_1_asks_only_for_the_proof_that_next_asks_for() {
        for profile in [Profile::Standard, Profile::Strict] {
            let b = body(Skill::Verify, profile);
            assert!(
                b.lines().any(|l| l == VERIFY_STEP_1),
                "{profile:?}: step 1 of verify is not the text of D146:\n{b}"
            );
        }
    }

    /// The body of the golden file of 0.7.1: the text between the front matter
    /// and the marker.
    fn golden_body(file: &str) -> &str {
        let rest = file.split_once("\n---\n\n").expect("front matter").1;
        rest.split_once("\n\n<!-- spec-dna harness")
            .expect("marker")
            .0
    }

    #[test]
    fn verify_of_lite_keeps_the_bytes_of_0_7_1() {
        let golden = include_str!("../tests/golden/harness/skills-0.7.1/spec-dna-verify.md");
        assert_eq!(body(Skill::Verify, Profile::Lite), golden_body(golden));
        assert!(!body(Skill::Verify, Profile::Lite).contains(VERIFY_STEP_1));
    }
}
