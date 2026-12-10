# Quickstart

This page gives the steps to install spec-dna, start it, use it with a coding agent, run a change, upgrade and uninstall. You need git, and you can use any coding agent. [Agents](agents.md) describes what each agent gets.

## Install

Each [release](https://github.com/AlexGavrilov939/spec-dna/releases) has these assets ([ADR 0003](adr/0003-distribution.md)):

- a binary for each of 7 targets: `spec-dna-<version>-<target>`, with the suffix `.exe` for Windows
- `SHA256SUMS`: the SHA-256 sum of each binary
- `spec-dna-pin.toml`: the version and the sums, in the form of `spec-dna.toml`
- a build-provenance attestation for each of these files

| Platform | Target |
| --- | --- |
| macOS, Apple silicon | `aarch64-apple-darwin` |
| macOS, Intel | `x86_64-apple-darwin` |
| Linux x86-64, glibc 2.17 or later | `x86_64-unknown-linux-gnu` |
| Linux arm64, glibc 2.17 or later | `aarch64-unknown-linux-gnu` |
| Linux x86-64, static (musl) | `x86_64-unknown-linux-musl` |
| Windows x86-64 | `x86_64-pc-windows-gnu` |
| Windows arm64 | `aarch64-pc-windows-gnullvm` |

On macOS and Linux, use these commands. They download the binary of your target, compare its sum with `SHA256SUMS`, and install it to `~/.local/bin`. They make the folder if it does not exist. Make sure that `~/.local/bin` is on your `PATH`:

```sh
v=0.9.2 t=aarch64-apple-darwin
base=https://github.com/AlexGavrilov939/spec-dna/releases/download/v$v
curl -fsSLO "$base/spec-dna-$v-$t" -fsSLO "$base/SHA256SUMS"
shasum -a 256 -c --ignore-missing SHA256SUMS     # Linux: sha256sum -c --ignore-missing SHA256SUMS
mkdir -p ~/.local/bin && install -m 755 "spec-dna-$v-$t" ~/.local/bin/spec-dna
spec-dna --version
```

Apple does not notarize the macOS binaries. `curl` does not set the quarantine attribute, so macOS starts the binary. If you download the binary with a browser, remove the attribute with `xattr -d com.apple.quarantine <file>`.

On Windows, use these commands in PowerShell:

```powershell
$v = "0.9.2"; $t = "x86_64-pc-windows-gnu"
$base = "https://github.com/AlexGavrilov939/spec-dna/releases/download/v$v"
Invoke-WebRequest "$base/spec-dna-$v-$t.exe" -OutFile spec-dna.exe
Invoke-WebRequest "$base/SHA256SUMS" -OutFile SHA256SUMS
(Get-FileHash spec-dna.exe -Algorithm SHA256).Hash.ToLower()
Select-String "spec-dna-$v-$t.exe" SHA256SUMS
```

Make sure that the 2 sums are equal. Then put `spec-dna.exe` in a directory on your `PATH`.

To verify the build provenance of a file, use the [GitHub CLI](https://cli.github.com). This step uses the network:

```sh
gh attestation verify "spec-dna-$v-$t" --repo AlexGavrilov939/spec-dna
```

The command prints nothing when its output goes to a file or a pipe, so check its exit code (0 means verified).

### Build from source

On another platform, or if your policy does not allow downloaded binaries, build the version from its tag. You need Rust 1.88 or later. For v0.4.2 and later, the command needs no package name. For v0.4.1 and earlier, add `spec-dna` at the end, because those tags have other packages with binaries.

```sh
cargo install --locked --git https://github.com/AlexGavrilov939/spec-dna --tag v0.9.2
```

A team can also build from a local or a private clone. Give its git URL to `--git`. A path without `file://` does not work.

```sh
cargo install --locked --git file:///srv/git/spec-dna --tag v0.9.2            # a local clone
cargo install --locked --git ssh://git@git.example.org/tools/spec-dna.git --tag v0.9.2  # a private host
```

Put the same URL into `spec-dna.toml` as `install-source = "<url>"`. Then the message of a version mismatch shows your source. The CI job below also builds from it.

## Start

Run these commands in the root of your git repository:

```sh
spec-dna init                # asks the questions with the detected defaults, shows a preview, then asks for a confirmation
spec-dna check
git add spec-dna.toml AGENTS.md CLAUDE.md REVIEW.md .claude evals   # `init` prints the full `git add` command
git commit -m "build: adopt spec-dna"
```

`init` detects the facts of the repository, for example the document directories, their types, the tests, the agent files, CI and hooks. [docs/init.md](init.md) lists all of them. `init` asks at most 14 questions, for example the profile, the layer graph, the change policy, the agent harness and the evals. Press Enter to keep a detected default. It shows the full `spec-dna.toml` and the files to create or change. It writes them only after you confirm.

`init` never edits a document. Without a terminal, or with `--non-interactive`, it uses the detected defaults. `--dry-run` shows the preview only.

`init` writes these files:

- `spec-dna.toml`, with the pinned version, the profile, the layer graph, the change policy and the document roots. A new project gets one mixed root (`docs`, or the directory of `--root <dir>`) and no `default-type`. The folder of a layer gives the type of a document, so `docs/requirements/loans.md` is a `requirements` document. [docs/config.md](config.md) gives all keys.
- One line in `CLAUDE.md`, and one line in `AGENTS.md`. In a new configuration of the profiles `standard` and `strict`, `init` writes `AGENTS.md` also when only `CLAUDE.md` exists. In the profile `lite`, it writes `AGENTS.md` only when `AGENTS.md` exists or `CLAUDE.md` does not exist. Codex, Cursor and many other agents read `AGENTS.md`. Claude Code reads `CLAUDE.md`. The line tells an agent to run `spec-dna context` once for a task that edits code or documents. It also tells the agent to run `spec-dna check` before the work is complete. It names the 5 rules of the disciplines (test first, cause first, proof before done, review is data and isolated work), the command `spec-dna skill show <name>` that prints the text of a skill, and the approval rule: an agent writes an approval commit only when the owner says so explicitly in the chat. The line has 400 bytes or fewer. On an existing project, `init` adds only this line, and the line never imports another file.
- The skill `.claude/skills/spec-dna/SKILL.md` for Claude Code, with the full procedure for agents.
- If you choose them: the CI job `.github/workflows/spec-dna.yml`, and a hook in `.pre-commit-config.yaml` or `.husky/pre-commit`.
- The Claude Code harness (level `lean` by default). It has agent files in `.claude/agents/`, the skills of the workflow pack that are on by default in `.claude/skills/spec-dna-*` (`spec-dna skill list` shows them; the level `full` writes all 11), `REVIEW.md`, entries in `.claude/settings.json` and a model-team line in `CLAUDE.md`. The agent file `acceptor.md` comes with the skill `review`, and the profile `lite` has none. The file `.claude/agents/Explore.md` replaces the built-in `Explore` subagent. [docs/harness.md](harness.md) describes the roles, the models, the hooks and how to remove that file. Each teammate needs spec-dna on `PATH` for the hooks.
- The starter files of the evals: the table `[evals]` in `spec-dna.toml`, and `evals/check.sh`, an example eval and its fixture in `evals/`. Question 14 writes them with the answer `skeleton`, the default of a new project, and writes nothing with the answer `none`. For the CI answer `github`, `init` also writes `.github/workflows/agent-evals.yml`. `init` starts no run, and the CI job runs only after you set the repository variable `SPEC_DNA_EVALS`. `init` prints the 2 commands for it. [docs/evals.md](evals.md) describes the evals.

`init` prints the bytes that it adds to the prompt prefix of each agent request. It also prints the `git add` command for the files that it wrote.

A new project gets the change process. Questions 4 and 5 propose the policy `three-class` and the gate `block`, and `init` writes the table `[change]`. Answer `none` to question 4 if you do not want the change process. `init` prints the line `docs/intent/*/spec.md @OWNER` for your `CODEOWNERS` file. It does not write that file. [docs/init.md](init.md) gives the details.

The profile sets which diagnostics fail `check`. The profiles are `lite` (only warnings, for adoption), `standard` (the default) and `strict`. [docs/profiles.md](profiles.md) gives the table.

### Pin the sums

`init` pins the version with `spec-dna = "<version>"`. To pin the sums of the binaries too, first commit the result of `init`. Save `spec-dna-pin.toml` of the release in the folder above the repository, and verify it with `gh attestation verify`. The command prints nothing when its output goes to a file or a pipe, so check its exit code (0 means verified).

Then run `spec-dna upgrade --pin-file ../spec-dna-pin.toml`. The command adds the table `[spec-dna-sha256]` to the end of `spec-dna.toml`, and it changes no other file. You can remove the lines of the targets that your team does not use. Commit the result in a commit that changes only `spec-dna.toml`. A configuration change is a change of its own (SD503).

With the sums, the CI job below downloads the release binary and verifies it. The message of a version mismatch gives the URL and the sum of the pinned binary. `check` validates the table. Each key must be an asset of the pinned version. Each sum must have 64 lowercase hexadecimal characters.

## Layers and areas

A layer is a named set of documents. It has a folder (`requirements/`, `decisions/`) and the types of the documents in it. Question 2 of `init` chooses the layers:

- `small`: for fewer than 30 documents, also in a new project. It has the layers `foundation`, `pending`, `rules`, `requirements`, `decisions`, `intent` and `incidents`.
- `default`: for 30 documents or more. It adds the layers `interfaces`, `procedures` and `research`.
- `custom`: with `--reconfigure`, it keeps the `[layers]` tables of the current `spec-dna.toml`.

A document of a type that no layer has gives SD303. To add a layer later, run `spec-dna layer add <name> --types <type>`. Then run `spec-dna init`, so that the skill lists the types of the new layers. Commit `spec-dna.toml` and the skill as a change of their own (SD503). `spec-dna layer list` shows the layers.

Question 3 chooses the areas: the folders of `requirements/`. `init` proposes at most 8 areas, and only if it finds 2 or more. It takes them from the top folders of the roots that hold requirements and from the app folders. The answer `none` gives one folder. `init` never proposes a group.

## Write documents

The id of a document is its path under the root, without `.md`. For example, `docs/requirements/loans.md` has the id `requirements/loans`. Write a requirement as a list item with a bold key. Cite the code in an inline code span:

```md
# Loans

## Requirements

- **loan-period**: When a member borrows a book, the library SHALL set the due date 14 days later.

The code is in `src/library/loans.py` (`checkout_book()`).
```

A document needs no `type:` line in the folder of its layer. To set another type, write it in the front matter. Or use `spec-dna new` to write the document from the template of its type, in the folder of its layer:

```sh
spec-dna new requirements loans          # docs/requirements/loans.md
spec-dna new decision pump-choice        # docs/decisions/pump-choice.md
spec-dna new rule water                  # docs/rules/water.md: rules that every change in its scope keeps
spec-dna new incident 2026-11-flooded-bed
spec-dna new terms                       # docs/terms.md: a top file has no id
spec-dna new intent add-drip-lines       # docs/intent/add-drip-lines/intent.md: one change
```

A new project has the small graph, with no layer for `procedure`, `interface` and `research`. `spec-dna layer add` adds a layer ([commands.md](commands.md#layer-add)).

There are 16 types: `product`, `system`, `terms`, `roadmap`, `questions`, `rule`, `requirements`, `interface`, `decision`, `procedure`, `incident`, `research`, `intent`, `spec`, `plan` and `summary`. [docs/types.md](types.md) gives their statuses, required sections, budgets and templates. `context` serves the layers in the order of the graph, from the most stable layer. It never serves a `research` document unless a target names it.

To link a test to a requirement, write a `covers:` tag in a comment of the test. This works in any language:

```python
# covers: requirements/loans#loan-period
def test_due_date_is_14_days_later():
    ...
```

`check` resolves each tag. In the `standard` profile, an active requirement without a test gives a warning (SD608). `show requirements/loans` lists the evidence of each requirement.

## Work with an agent

The instruction line that `init` wrote tells an agent what to do. The agent can be any coding agent. The steps are the same:

1. Before the agent edits a file, it runs `spec-dna context <path>`. The command gives the sections that cite the file, with their dependencies and decisions.
2. The agent edits the code and the documents of the change.
3. Before the work is complete, the agent runs `spec-dna check`. It fixes each new error that `check` reports.

A person can run the same commands. [Daily use](#daily-use) lists them. The skill, the hooks and the evals are for Claude Code. [Agents](agents.md) gives the details.

## Daily use

```sh
spec-dna context src/library/loans.py   # before you change a file: the sections that cite it
spec-dna context requirements/loans     # a document, its dependencies and its decisions
spec-dna show requirements/loans#loan-period   # one section or requirement
spec-dna check                          # before a commit: exit 1 on a new error
spec-dna mv requirements/loans requirements/circulation/loans  # move a document; the old id stays as an alias
spec-dna mv requirements/loans#loan-period requirements/policy # move a requirement into the document `requirements/policy`
spec-dna mv requirements/loans#holds requirements/loans#fines requirements/circulation  # split: move 2 sections into a new document
spec-dna show --conventions decision    # the project rules for a type: `[conventions]` in spec-dna.toml
```

`check` warns when a change removes a path or an identifier that a document cites (SD606, SD607). Update that document in the same change. For an accepted decision, do not change its text. Add an amendment section (`## Amendments`) that names the new path or identifier. To make these warnings errors, set `[rules] drift = "error"`, or use the `strict` profile.

To change an accepted decision, do one of these actions:

- Amend the decision if its outcome stays. Add the detail, the limit or the new code path under `## Amendments`.
- Supersede the decision if its outcome changes. Write a new decision with `supersedes: [<old id>]`. Set the status of the old decision to `superseded`.

`check` lists the errors and the drift warnings first. Then it gives the fix of each listed code. For the prose lint warnings (SD801 to SD805), it gives one count for each code. `spec-dna check --lint` lists them. The lint runs in the `strict` profile only. `--lint` runs it in any profile, as a report that never fails the gate.

For another warning code with more than 10 diagnostics, such as SD608 on a mature corpus, `check` also gives one count. `spec-dna check --json` lists each diagnostic.

If `check` reports SD702 (a document over its hard budget), split the document with one `mv` command. Name the keys or the sections. Name a new or an existing requirements document. The old ids of `HEAD` stay as aliases. A key that is new in the change needs no alias. A preservation check runs before `mv` changes a file.

Split a document only for a size error: SD702, and in the `strict` profile also SD701, SD703 and SD704. A size warning needs no split.

## Run a change

A change is a folder `docs/intent/<slug>/` with an intent, a spec and a plan. Question 4 of `init` chooses the change policy, and question 5 chooses the gate. A new project gets `three-class` and `block`. A project with no `[change]` table has the policy `none`, so it has no change gate.

```sh
spec-dna new intent sensor-timeout   # docs/intent/sensor-timeout/intent.md: start a change
spec-dna next sensor-timeout         # the checklist to the next gate
spec-dna status                      # each change, its class, its stage and its next gate
spec-dna finish sensor-timeout       # apply the delta, check the evidence, delete the folder
```

`next` marks each line done or open. Its last line gives the edit that approves the artifact. To approve a document, run `spec-dna approve <slug> <artifact>` in a terminal of your own. The command sets the status and commits it alone. `finish` works in the working tree and commits nothing. `spec-dna finish <slug> --dry-run` prints the diff only. [The change guide](guides/change.md) takes one change from the intent to `finish`.

## CI

Run the gate against the merge base. `spec-dna init` writes this GitHub Actions job, with your base branch in place of `main`. The job installs the pinned version in one of 2 ways:

- If `spec-dna.toml` has the sum of the Linux asset in `[spec-dna-sha256]` and no `install-source`, the job downloads that asset and verifies its SHA-256 sum. A different sum stops the job.
- Otherwise, the job builds the pinned version from source.

The job needs no action other than `actions/checkout`. It needs no token and no cache.

```yaml
name: Specs
on: pull_request
permissions: {}
jobs:
  spec-dna:
    runs-on: ubuntu-24.04
    permissions:
      contents: read
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          fetch-depth: 0
          persist-credentials: false
      - name: Install the pinned spec-dna
        run: |
          pin=$(sed -n 's/^spec-dna = "\(.*\)"/\1/p' spec-dna.toml)
          src=$(sed -n 's/^install-source = "\(.*\)"/\1/p' spec-dna.toml)
          asset="spec-dna-$pin-x86_64-unknown-linux-gnu"
          sum=$(sed -n "s/^\"$asset\" = \"\(.*\)\"/\1/p" spec-dna.toml)
          if [ -z "$src" ] && [ -n "$sum" ]; then
            curl --fail --silent --show-error --location --output "$RUNNER_TEMP/$asset" "https://github.com/AlexGavrilov939/spec-dna/releases/download/v$pin/$asset"
            echo "$sum  $RUNNER_TEMP/$asset" | sha256sum --check -
            install -D -m 755 "$RUNNER_TEMP/$asset" "$HOME/.local/bin/spec-dna"
            echo "$HOME/.local/bin" >> "$GITHUB_PATH"
          else
            cargo install --locked --git "${src:-https://github.com/AlexGavrilov939/spec-dna}" --tag "v$pin" spec-dna
          fi
      - run: spec-dna check --base "origin/${GITHUB_BASE_REF:-main}"
```

For a private `install-source`, give the job read access to it, for example with a deploy key.

For the evals skeleton, `init` writes a second workflow, `.github/workflows/agent-evals.yml`. [docs/evals.md](evals.md) describes it.

## Upgrade

1. Download `spec-dna-pin.toml` of the new release. Save it outside the repository, for example in the folder above it, because `upgrade` needs a clean tree. Verify it with `gh attestation verify ../spec-dna-pin.toml --repo AlexGavrilov939/spec-dna`. The command prints nothing when its output goes to a file or a pipe, so check its exit code (0 means verified).
2. Install the new binary. Verify it against its sum in `spec-dna-pin.toml`.
3. Commit or stash your changes. Run `spec-dna upgrade --dry-run --pin-file ../spec-dna-pin.toml` to see the diff.
4. Run `spec-dna upgrade --pin-file ../spec-dna-pin.toml`. It moves the pin and the sums in `spec-dna.toml` to the new version. It also writes the adapters and the harness files of the new version, and it keeps a harness file that you edited.
5. Run `spec-dna check`. Commit the result.

A project with no table `[spec-dna-sha256]` needs no `--pin-file`. With the flag, `upgrade` adds the table.

If the pin and the binary have different versions, `check`, `init`, `status` and `next` stop with exit code 3. The message gives the steps to install the pinned version. It also gives the steps to move the project to the version of the binary. To return to the old version, install it and revert the upgrade commit. To keep a branch on its older pin until its change ends, see [Keep 2 versions](#keep-2-versions).

To upgrade a project of 0.5 to 0.6, use `spec-dna upgrade`. It moves the pin, the types, the statuses and the harness names. The [upgrade guide](guides/upgrade-0.5.md) gives the steps.

To upgrade a project of 0.6 to 0.7, use `spec-dna upgrade`. The [upgrade guide for 0.6](guides/upgrade-0.6.md) gives the steps and the undo.

To add the agent harness to a project of 0.4 or older, run `spec-dna init --reconfigure`. Choose a level. An upgrade alone does not add it.

A change applies when you upgrade from 0.1 to 0.2. A configuration without `profile` uses `standard`. In this profile, the requirement lint is off, and an active requirement without evidence gives SD608. [docs/profiles.md](profiles.md#changes-from-01) gives the 2 rules that keep the behavior of 0.1. `spec-dna init --reconfigure` asks the questions again, with the current values as defaults.

## Keep 2 versions

You install one global binary, but each branch of a project can pin another version. A command on a branch with a different pin stops with exit code 3. You can keep the older binary of the pin beside the new one. Then spec-dna runs the older binary for that branch, and you do not upgrade each branch at once. The rules of the older version stay the rules of that branch, as in CI.

spec-dna runs the binary of the pin when all of these conditions are true:

- The pin in `spec-dna.toml` is 3 numbers, for example `0.8.2`.
- The pin is 0.8.0 or later, and older than your binary. For the binary 0.9.2, the pins 0.8.0, 0.8.1, 0.8.2, 0.9.0 and 0.9.1 qualify. The pins 0.7.9, 0.9.3 and 1.0.0 do not.
- The file `<versions>/<pin>/bin/spec-dna` exists. On Windows, the file is `spec-dna.exe`.
- Your binary is not the build of the checkout of spec-dna itself (a tree binary).

If one condition is false, no other binary runs. Then `check`, `classify`, `status`, `next`, `finish` and `init` stop with exit code 3. A read command, such as `context`, prints a warning and runs the rules of your binary. For a pin from 0.8.0 that is older than your binary, the message of exit code 3 names the file `<versions>/<pin>/bin/spec-dna`, and `cargo install` with `--root`. It names no command that writes the binary on `PATH`. `upgrade`, `hook` and `outline` never run another binary.

The folder `<versions>` is the value of the variable `SPEC_DNA_VERSIONS`, when it is set and not empty. The value must be an absolute path. A relative path gives no folder, because a repository must not choose the file that runs. If the variable is not set, the folder is `$XDG_DATA_HOME/spec-dna/versions`, or `$HOME/.local/share/spec-dna/versions` if `XDG_DATA_HOME` is not set. On Windows it is `%LOCALAPPDATA%\spec-dna\versions`. A repository cannot set this variable.

The command prints one line on stderr, then runs the older binary with the same arguments, the same folder and the same streams. The output, the `--json` text and the exit code are those of the older binary:

```text
spec-dna: spec-dna.toml pins 0.8.2, and this binary is 0.9.2; it runs /home/you/.local/share/spec-dna/versions/0.8.2/bin/spec-dna
```

The older binary has no rule of the newer one. For example, a binary of 0.8.2 does not know `classify`, so it exits with code 2 for that command.

To install the version of the pin, use the steps for your platform. On macOS and Linux, download the binary and compare its sum:

```sh
v=0.8.2 t=aarch64-apple-darwin
d="${SPEC_DNA_VERSIONS:-${XDG_DATA_HOME:-$HOME/.local/share}/spec-dna/versions}/$v/bin"
base=https://github.com/AlexGavrilov939/spec-dna/releases/download/v$v
curl -fsSLO "$base/spec-dna-$v-$t" -fsSLO "$base/SHA256SUMS"
shasum -a 256 -c --ignore-missing SHA256SUMS && mkdir -p "$d" && install -m 755 "spec-dna-$v-$t" "$d/spec-dna"     # Linux: sha256sum -c --ignore-missing SHA256SUMS
```

To build from source, use the folder `<versions>/<pin>` as the root of `cargo install`:

```sh
v=0.8.2
cargo install --locked --git https://github.com/AlexGavrilov939/spec-dna --tag "v$v" --root "${SPEC_DNA_VERSIONS:-${XDG_DATA_HOME:-$HOME/.local/share}/spec-dna/versions}/$v" spec-dna
```

On Windows, use these commands in PowerShell:

```powershell
$v = "0.8.2"; $t = "x86_64-pc-windows-gnu"
$d = "$env:LOCALAPPDATA\spec-dna\versions\$v\bin"
$tmp = Join-Path $env:TEMP "spec-dna-$v-$t.exe"
Invoke-WebRequest "https://github.com/AlexGavrilov939/spec-dna/releases/download/v$v/spec-dna-$v-$t.exe" -OutFile $tmp
(Get-FileHash $tmp -Algorithm SHA256).Hash.ToLower()
```

If the sum is equal to the sum of your target in `[spec-dna-sha256]` of the `spec-dna.toml` of the branch, move the file to its final path:

```powershell
New-Item -ItemType Directory -Force $d | Out-Null
Move-Item $tmp "$d\spec-dna.exe"
```

The `sh` commands install the file only if its sum is in `SHA256SUMS`. You can also compare it with the line of your target in `[spec-dna-sha256]` of the `spec-dna.toml` of the branch. spec-dna does not compute this sum. A program in the folder runs with your rights, as each program on your `PATH` does, so compare the sum before you use the file. spec-dna refuses a file that is empty, or that starts with no script line or program header.

A hook that runs `spec-dna check --staged` also gets the rules of the older version. While the pin differs and no binary of the pin is installed, the hook refuses each commit. Install the binary of the pin, or make the upgrade the first commit of the branch. The hooks of Claude Code (`spec-dna hook`) read no pin, so they run the binary on your `PATH`. To stop the dispatch for a version, delete its folder. [Troubleshooting](troubleshooting.md#the-pin-and-the-binary-have-different-versions) gives the cases.

## Uninstall

If the project has the agent harness, first run `spec-dna init --reconfigure` and choose `none`. `init` removes the generated agent files, the skills, `REVIEW.md`, the model-team line of `CLAUDE.md` and the hook handlers. It keeps the table `[evals]` and the files of the evals.

If `[harness]` has `agents-skills = true`, first set it to `false` in `spec-dna.toml`. With `true`, `init --reconfigure` keeps the key and writes the copies in `.agents/skills/` again, also at the level `none`. With `false`, `init` removes each copy that has no hand edit. It keeps a copy that you edited, and it names that copy.

```sh
rm spec-dna.toml
rm -r .claude/skills/spec-dna "$(git rev-parse --git-dir)/spec-dna"
rmdir .claude/skills/spec-dna-* 2>/dev/null || true
rmdir -p .claude/skills 2>/dev/null || true
if [ ! -L .agents/skills ]; then
  rm -rf .agents/skills/spec-dna
  rmdir .agents/skills/spec-dna-* 2>/dev/null || true
  rmdir -p .agents/skills 2>/dev/null || true
fi
for f in AGENTS.md CLAUDE.md; do
  [ -f "$f" ] || continue
  awk '/<!-- spec-dna v/ { held = 0; next } $0 == "" { held++; next }
    { for (; held > 0; held--) print ""; print }
    END { for (; held > 0; held--) print "" }' "$f" > "$f.tmp" && mv "$f.tmp" "$f"
  [ -s "$f" ] || rm "$f"
done
cargo uninstall spec-dna
```

The loop removes the generated line and the blank line before it. It deletes a file that has no other text. The `rmdir` lines remove only the folders that are empty, so a skill file that you edited stays in `.claude/skills/` or in `.agents/skills/`. The block leaves `.agents/skills` alone when it is a symbolic link. If `init` wrote the CI job or a hook, also remove `.github/workflows/spec-dna.yml` and the `spec-dna` hook in `.pre-commit-config.yaml` or `.husky/pre-commit`. If `init` wrote the evals, also remove the folder `evals` (the value of `[evals] dir`) and `.github/workflows/agent-evals.yml`. `init --reconfigure` keeps these files, because it never deletes a file that you can edit. Your documents are Markdown files, and they do not change.
