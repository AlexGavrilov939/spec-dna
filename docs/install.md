# Install spec-dna

This page lets you install the binary on any platform, verify it, and remove it again. spec-dna is 1 binary, and it needs git on your `PATH`.

## One line

On macOS and Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/AlexGavrilov939/spec-dna/master/install.sh | sh
```

The script [`install.sh`](../install.sh) finds the target of your computer. It downloads the binary and `SHA256SUMS`. It installs the binary only when the 2 SHA-256 sums agree and the binary starts. It never uses `sudo`.

To read the script before you run it, use 2 steps:

```sh
curl -fsSLO https://raw.githubusercontent.com/AlexGavrilov939/spec-dna/master/install.sh
sh install.sh
```

| Option | Default | It sets |
| --- | --- | --- |
| `--version <x.y.z>` | the latest release | the version to install |
| `--dir <folder>` | `~/.local/bin` | the folder of the binary |

For example: `sh install.sh --version 0.12.1 --dir ~/bin`.

## With your coding agent

Paste this into your coding agent, in the repository:

```text
Install spec-dna in this repository. Follow
https://raw.githubusercontent.com/AlexGavrilov939/spec-dna/master/docs/install.md
section "The steps for the agent". Ask me each question there, and wait.
```

## The steps for the agent

An agent follows these steps for the person.

1. Download `https://raw.githubusercontent.com/AlexGavrilov939/spec-dna/master/install.sh` into a temporary folder. Read it, then run `sh install.sh`. It installs only when the SHA-256 sum agrees. If it fails, stop and show the message.
2. Use the path that `install.sh` printed after `installed:` in each step below, also when the shell finds another `spec-dna` first. Run it with `--version`.
3. Ask the person these 3 questions, and wait for the answers:
    - Which profile: `lite`, `standard` or `strict`? `lite` warns, `standard` blocks, `strict` blocks more.
    - Do you want the change process (intent, plan, `finish`)?
    - Do you use Claude Code, and do you want its roles, skills and hooks?
4. Write a file outside the repository with the answers. The first line is `profile = "<the profile>"`. For no change process, add `change-policy = "none"`. For no Claude Code parts, add `harness = "none"` and `evals = "none"`.
5. Run `spec-dna init --answers <the file> --dry-run`. The output holds the diff of each file. Show the person the names of the files only, each name once, and wait for a yes.
6. Run `spec-dna init --answers <the file>`, then `spec-dna check`.
7. Report these facts: the version, the folder of the binary, each file that `init` wrote and the result of `check`. Do not commit. Give the person the `git add` command that `init` printed.

## Update

1. Install the new binary: run `install.sh` again. It copies the binary that it replaces to `<versions>/<its version>/bin/spec-dna`, so a branch that pins that version keeps working (see [Keep 2 versions](guides/upgrade.md#keep-2-versions)). It does not overwrite a copy that exists, and it keeps nothing when the replaced binary has the new version, when there is none, or when the folder `<versions>` is not an absolute path or cannot be written.
2. In the repository, on a clean tree, run `spec-dna upgrade`. A project with SHA-256 sums in `spec-dna.toml` gives `--pin-file <spec-dna-pin.toml>` of the release.
3. Commit the paths that `upgrade` prints.

A branch that still pins an older version (0.8.0 or later) keeps working when that binary is installed beside the new one. This command installs it there:

```sh
d="${SPEC_DNA_VERSIONS:-${XDG_DATA_HOME:-$HOME/.local/share}/spec-dna/versions}/0.9.1/bin"
sh install.sh --version 0.9.1 --dir "$d"
```

[Keep 2 versions](guides/upgrade.md#keep-2-versions) gives the folder on each platform and the rules.

## cargo binstall

[`cargo binstall`](https://github.com/cargo-bins/cargo-binstall) downloads the binary of the release. The crate is not on crates.io, so give the git URL:

```sh
cargo binstall --git https://github.com/AlexGavrilov939/spec-dna spec-dna
```

## By hand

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
v=0.12.1 t=aarch64-apple-darwin
base=https://github.com/AlexGavrilov939/spec-dna/releases/download/v$v
curl -fsSLO "$base/spec-dna-$v-$t" -fsSLO "$base/SHA256SUMS"
# Linux: sha256sum -c --ignore-missing SHA256SUMS
shasum -a 256 -c --ignore-missing SHA256SUMS
mkdir -p ~/.local/bin && install -m 755 "spec-dna-$v-$t" ~/.local/bin/spec-dna
spec-dna --version
```

Apple does not notarize the macOS binaries. `curl` does not set the quarantine attribute, so macOS starts the binary. If you download the binary with a browser, remove the attribute with `xattr -d com.apple.quarantine <file>`.

On Windows, use these commands in PowerShell:

```powershell
$v = "0.12.1"; $t = "x86_64-pc-windows-gnu"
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

## Build from source

On another platform, or if your policy does not allow downloaded binaries, build the version from its tag. You need Rust 1.88 or later. For v0.4.2 and later, the command needs no package name. For v0.4.1 and earlier, add `spec-dna` at the end, because those tags have other packages with binaries.

```sh
cargo install --locked --git https://github.com/AlexGavrilov939/spec-dna --tag v0.12.1
```

A team can also build from a local or a private clone. Give its git URL to `--git`. A path without `file://` does not work.

```sh
# a local clone
cargo install --locked --git file:///srv/git/spec-dna --tag v0.12.1
# a private host
cargo install --locked --git ssh://git@git.example.org/tools/spec-dna.git --tag v0.12.1
```

Put the same URL into `spec-dna.toml` as `install-source = "<url>"`. Then the message of a version mismatch shows your source. The [CI job](guides/ci.md#the-job) also builds from it.

## Uninstall

If the project has the agent harness, first run `spec-dna init --reconfigure` and choose `none`. `init` removes the generated agent files, the skills, `REVIEW.md`, the model-team line of `CLAUDE.md` and the hook handlers. It keeps the table `[evals]` and the files of the evals.

If `[harness]` has `agents-skills = true`, first set it to `false` in `spec-dna.toml`. With `true`, `init --reconfigure` keeps the key and writes the copies in `.agents/skills/` again, also at the level `none`. With `false`, `init` removes each copy that has no hand edit. It keeps a copy that you edited, and it names that copy.

```sh
rm spec-dna.toml
rm -rf .claude/skills/spec-dna "$(git rev-parse --git-dir)/spec-dna"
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
```

Then remove the program. For the install script or a download, run `rm ~/.local/bin/spec-dna`, or remove the file from the folder that you chose. For a build with cargo, run `cargo uninstall spec-dna`.

The loop removes the generated line and the blank line before it. It deletes a file that has no other text. The `rmdir` lines remove only the folders that are empty, so a skill file that you edited stays in `.claude/skills/` or in `.agents/skills/`. The block leaves `.agents/skills` alone when it is a symbolic link. If `init` wrote the CI job or a hook, also remove `.github/workflows/spec-dna.yml` and the `spec-dna` hook in `.pre-commit-config.yaml` or `.husky/pre-commit`. If `init` wrote the evals, also remove the folder `evals` (the value of `[evals] dir`) and `.github/workflows/agent-evals.yml`. `init --reconfigure` keeps these files, because it never deletes a file that you can edit. Your documents are Markdown files, and they do not change.

Next: [Quickstart: your first change](quickstart.md).
