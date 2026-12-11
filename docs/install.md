# Install spec-dna

This page gives each way to install the binary and to verify it. spec-dna is 1 binary, and it needs git on your `PATH`.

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

For example: `sh install.sh --version 0.9.2 --dir ~/bin`.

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

## Build from source

On another platform, or if your policy does not allow downloaded binaries, build the version from its tag. You need Rust 1.88 or later. For v0.4.2 and later, the command needs no package name. For v0.4.1 and earlier, add `spec-dna` at the end, because those tags have other packages with binaries.

```sh
cargo install --locked --git https://github.com/AlexGavrilov939/spec-dna --tag v0.9.2
```

A team can also build from a local or a private clone. Give its git URL to `--git`. A path without `file://` does not work.

```sh
cargo install --locked --git file:///srv/git/spec-dna --tag v0.9.2            # a local clone
cargo install --locked --git ssh://git@git.example.org/tools/spec-dna.git --tag v0.9.2  # a private host
```

Put the same URL into `spec-dna.toml` as `install-source = "<url>"`. Then the message of a version mismatch shows your source. The [CI job](quickstart.md#ci) of the quickstart also builds from it.
