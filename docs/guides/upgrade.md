# Upgrade spec-dna

This page lets you move a project to a new version of spec-dna, and keep a branch on the older one while its change ends.

## The steps

1. Download `spec-dna-pin.toml` of the new release. Save it outside the repository, for example in the folder above it, because `upgrade` needs a clean tree. Verify it with `gh attestation verify ../spec-dna-pin.toml --repo AlexGavrilov939/spec-dna`. The command prints nothing when its output goes to a file or a pipe, so check its exit code (0 means verified).
2. Install the new binary. Verify it against its sum in `spec-dna-pin.toml`.
3. Commit or stash your changes. Run `spec-dna upgrade --dry-run --pin-file ../spec-dna-pin.toml` to see the diff.
4. Run `spec-dna upgrade --pin-file ../spec-dna-pin.toml`. It moves the pin and the sums in `spec-dna.toml` to the new version. It also writes the adapters and the harness files of the new version, and it keeps a harness file that you edited.
5. Run `spec-dna check`. Commit the result.

If `[system] tracked` is `true` and the committed export has a relation id that is not the letter `r` and 16 hexadecimal digits, `upgrade` prints 1 line on the standard error. The line says that the next `spec-dna system build` rewrites the relation ids of the export. `upgrade` changes no export. Run the build, and commit the export and its stamp. If the build warns that it keeps the ids of LikeC4, the line stays.

A project with no table `[spec-dna-sha256]` needs no `--pin-file`. With the flag, `upgrade` adds the table.

If the pin and the binary have different versions, `check`, `init`, `status` and `next` stop with exit code 3. The message gives the steps to install the pinned version. It also gives the steps to move the project to the version of the binary. To return to the old version, install it and revert the upgrade commit. To keep a branch on its older pin until its change ends, see [Keep 2 versions](#keep-2-versions).

To upgrade a project of 0.5 to 0.6, use `spec-dna upgrade`. It moves the pin, the types, the statuses and the harness names. The [upgrade guide](upgrade-0.5.md) gives the steps.

To upgrade a project of 0.6 to 0.7, use `spec-dna upgrade`. The [upgrade guide for 0.6](upgrade-0.6.md) gives the steps and the undo.

To add the agent harness to a project of 0.4 or older, run `spec-dna init --reconfigure`. Choose a level. An upgrade alone does not add it.

A change applies when you upgrade from 0.1 to 0.2. A configuration without `profile` uses `standard`. In this profile, the requirement lint is off, and an active requirement without evidence gives SD608. [docs/profiles.md](../profiles.md#changes-from-01) gives the 2 rules that keep the behavior of 0.1. `spec-dna init --reconfigure` asks the questions again, with the current values as defaults.

## Keep 2 versions

You install one global binary, but each branch of a project can pin another version. A command on a branch with a different pin stops with exit code 3. You can keep the older binary of the pin beside the new one. Then spec-dna runs the older binary for that branch, and you do not upgrade each branch at once. The rules of the older version stay the rules of that branch, as in CI.

spec-dna runs the binary of the pin when all of these conditions are true:

- The pin in `spec-dna.toml` is 3 numbers, for example `0.8.2`.
- The pin is 0.8.0 or later, and older than your binary. For the binary 0.12.1, the pins 0.8.0, 0.8.1, 0.8.2, 0.9.0, 0.9.1, 0.9.2, 0.9.3, 0.10.0, 0.10.1, 0.10.2, 0.10.3, 0.10.4, 0.11.0 and 0.12.0 qualify. The pins 0.7.9, 0.12.1 and 1.0.0 do not.
- The file `<versions>/<pin>/bin/spec-dna` exists. On Windows, the file is `spec-dna.exe`.
- Your binary is not the build of the checkout of spec-dna itself (a tree binary).

If one condition is false, no other binary runs. Then `check`, `classify`, `status`, `next`, `finish` and `init` stop with exit code 3. A read command, such as `context`, prints a warning and runs the rules of your binary. For a pin from 0.8.0 that is older than your binary, the message of exit code 3 names the file `<versions>/<pin>/bin/spec-dna`, and `cargo install` with `--root`. It names no command that writes the binary on `PATH`. `upgrade`, `hook` and `outline` never run another binary.

`install.sh` puts the binary that it replaces in this place, when the place is free. The binary of the pin of a branch is then there after an upgrade.

The folder `<versions>` is the value of the variable `SPEC_DNA_VERSIONS`, when it is set and not empty. The value must be an absolute path. A relative path gives no folder, because a repository must not choose the file that runs. If the variable is not set, the folder is `$XDG_DATA_HOME/spec-dna/versions`, or `$HOME/.local/share/spec-dna/versions` if `XDG_DATA_HOME` is not set. On Windows it is `%LOCALAPPDATA%\spec-dna\versions`. A repository cannot set this variable.

The command prints one line on stderr, then runs the older binary with the same arguments, the same folder and the same streams. The output, the `--json` text and the exit code are those of the older binary:

```text
spec-dna: spec-dna.toml pins 0.8.2, and this binary is 0.12.1; it runs /home/you/.local/share/spec-dna/versions/0.8.2/bin/spec-dna
```

The older binary has no rule of the newer one. For example, a binary of 0.8.2 does not know `classify`, so it exits with code 2 for that command.

To install the version of the pin, use the steps for your platform. On macOS and Linux, download the binary and compare its sum:

```sh
v=0.8.2 t=aarch64-apple-darwin
d="${SPEC_DNA_VERSIONS:-${XDG_DATA_HOME:-$HOME/.local/share}/spec-dna/versions}/$v/bin"
base=https://github.com/AlexGavrilov939/spec-dna/releases/download/v$v
curl -fsSLO "$base/spec-dna-$v-$t" -fsSLO "$base/SHA256SUMS"
# Linux: sha256sum -c --ignore-missing SHA256SUMS
shasum -a 256 -c --ignore-missing SHA256SUMS && mkdir -p "$d" && install -m 755 "spec-dna-$v-$t" "$d/spec-dna"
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

A hook that runs `spec-dna check --staged` also gets the rules of the older version. While the pin differs and no binary of the pin is installed, the hook refuses each commit. Install the binary of the pin, or make the upgrade the first commit of the branch. The hooks of Claude Code (`spec-dna hook`) read no pin, so they run the binary on your `PATH`. To stop the dispatch for a version, delete its folder. [Troubleshooting](../troubleshooting.md#the-pin-and-the-binary-have-different-versions) gives the cases.

Next: [The first summary of a project](first-summary.md).
