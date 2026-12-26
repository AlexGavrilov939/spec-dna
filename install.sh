#!/bin/sh
# Installs spec-dna from a release of GitHub.
#
# Usage: sh install.sh [--version <x.y.z>] [--dir <folder>]
#
# The script finds the target of this computer, downloads the binary and
# SHA256SUMS, and installs the binary only when its SHA-256 sum agrees with
# that file. The default folder is ~/.local/bin and the default version is the
# latest release. The script never uses sudo.
#
# SPEC_DNA_BASE_URL gives the folder that holds the assets of the version, for
# a mirror or a test.

set -eu

repo=https://github.com/AlexGavrilov939/spec-dna

die() {
  echo "spec-dna install: $*" >&2
  exit 1
}

usage() {
  echo "usage: sh install.sh [--version <x.y.z>] [--dir <folder>]"
}

target() {
  os=$(uname -s)
  arch=$(uname -m)
  case "$os $arch" in
  "Darwin arm64") echo aarch64-apple-darwin ;;
  "Darwin x86_64") echo x86_64-apple-darwin ;;
  "Linux x86_64" | "Linux amd64")
    if ldd --version 2>&1 | grep -qi musl; then
      echo x86_64-unknown-linux-musl
    else
      echo x86_64-unknown-linux-gnu
    fi
    ;;
  "Linux aarch64" | "Linux arm64")
    if ldd --version 2>&1 | grep -qi musl; then
      die "no binary for Linux arm64 with musl; build from source: $repo/blob/master/docs/install.md"
    fi
    echo aarch64-unknown-linux-gnu
    ;;
  *) die "no binary for $os $arch; see $repo/blob/master/docs/install.md" ;;
  esac
}

# Downloads the URL $1 into the file $2.
fetch() {
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL "$1" -o "$2" || die "cannot download $1"
  elif command -v wget >/dev/null 2>&1; then
    wget -q "$1" -O "$2" || die "cannot download $1"
  else
    die "needs curl or wget"
  fi
}

# The latest release: the redirect of /releases/latest ends with its tag.
latest() {
  command -v curl >/dev/null 2>&1 || die "needs curl to find the latest release; give --version"
  url=$(curl -fsSLI -o /dev/null -w '%{url_effective}' "$repo/releases/latest") ||
    die "cannot read $repo/releases/latest; give --version"
  case $url in
  */tag/v*) echo "${url##*/tag/v}" ;;
  *) die "no release at $url; give --version" ;;
  esac
}

sha256() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d' ' -f1
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | cut -d' ' -f1
  else
    die "needs sha256sum or shasum to check the download"
  fi
}

main() {
  version=
  dir=
  while [ $# -gt 0 ]; do
    case $1 in
    --version)
      [ $# -ge 2 ] || die "--version needs a value"
      version=${2#v}
      shift 2
      ;;
    --dir)
      [ $# -ge 2 ] || die "--dir needs a value"
      dir=$2
      shift 2
      ;;
    -h | --help)
      usage
      return 0
      ;;
    *) die "unknown option $1; $(usage)" ;;
    esac
  done
  if [ -z "$dir" ]; then
    [ -n "${HOME:-}" ] || die "HOME is not set; give --dir"
    dir=$HOME/.local/bin
  fi
  while [ "$dir" != / ] && [ "${dir%/}" != "$dir" ]; do dir=${dir%/}; done
  [ ! -d "$dir/spec-dna" ] || die "$dir/spec-dna is a folder; give --dir with another folder"

  t=$(target)
  if [ -z "$version" ]; then
    [ -z "${SPEC_DNA_BASE_URL:-}" ] || die "give --version with SPEC_DNA_BASE_URL"
    version=$(latest)
  fi
  asset=spec-dna-$version-$t
  base=${SPEC_DNA_BASE_URL:-$repo/releases/download/v$version}

  tmp=$(mktemp -d "${TMPDIR:-/tmp}/spec-dna-install.XXXXXX")
  staged=
  trap 'rm -rf "$tmp"; [ -z "$staged" ] || rm -f "$staged"' EXIT
  trap 'exit 1' HUP INT TERM

  fetch "$base/$asset" "$tmp/$asset"
  fetch "$base/SHA256SUMS" "$tmp/SHA256SUMS"
  want=$(awk -v name="$asset" '$2 == name || $2 == "*" name { print $1 }' "$tmp/SHA256SUMS")
  [ -n "$want" ] || die "SHA256SUMS has no line for $asset; nothing is installed"
  got=$(sha256 "$tmp/$asset")
  [ "$got" = "$want" ] ||
    die "the SHA-256 sum of $asset does not agree with SHA256SUMS; nothing is installed"

  mkdir -p "$dir" || die "cannot make $dir; give --dir with a folder that you can write"
  # A copy and a rename in the same folder: an install that stops half way
  # keeps the old binary.
  staged=$dir/.spec-dna.$$
  cp "$tmp/$asset" "$staged" || die "cannot write in $dir"
  chmod 755 "$staged"
  # A binary of the wrong target does not start, for example a glibc binary on
  # a musl system with no `ldd`.
  "$staged" --version >/dev/null 2>&1 ||
    die "$asset does not start on this computer; nothing is installed"
  kept=$(keep_replaced "$dir" "$version") || kept=
  mv -f "$staged" "$dir/spec-dna"
  staged=

  echo "spec-dna $version ($t)"
  echo "  from: $base/$asset"
  echo "  SHA-256 agrees with SHA256SUMS: $got"
  echo "  installed: $dir/spec-dna"
  [ -z "$kept" ] || echo "  kept the version that it replaces: $kept"
  case ":${PATH:-}:" in
  *":$dir:"*) ;;
  *) echo "  note: $dir is not on your PATH. Add it, for example: export PATH=\"$dir:\$PATH\"" ;;
  esac
  echo "  The sum proves that the download is complete, not who built it. To check the build:"
  quoted=$(printf '%s' "$dir/spec-dna" | sed "s/'/'\\\\''/g")
  echo "  gh attestation verify '$quoted' --repo AlexGavrilov939/spec-dna"
}

# Copies the binary that an install replaces to the folder of the versions, so
# a branch that pins it keeps working (docs/guides/upgrade.md, "Keep 2 versions").
# It prints the path of the copy. It prints nothing and fails nothing when there
# is no older binary, when it has the version that is installed, when its copy
# exists, or when the folder of the versions is not an absolute path.
keep_replaced() {
  [ -x "$1/spec-dna" ] && [ -f "$1/spec-dna" ] || return 0
  old=$("$1/spec-dna" --version 2>/dev/null | awk '$1 == "spec-dna" { print $2; exit }')
  case $old in
  "" | "$2" | *[!0-9.]*) return 0 ;;
  esac
  vdir=${SPEC_DNA_VERSIONS:-${XDG_DATA_HOME:-${HOME:-}/.local/share}/spec-dna/versions}
  case $vdir in
  /*) ;;
  *) return 0 ;;
  esac
  case $1 in "$vdir"/*) return 0 ;; esac
  copy=$vdir/$old/bin/spec-dna
  [ ! -e "$copy" ] || return 0
  # A copy and a rename: a copy that stops half way leaves no file to trust.
  if mkdir -p "$vdir/$old/bin" 2>/dev/null &&
    cp "$1/spec-dna" "$copy.$$" 2>/dev/null &&
    chmod 755 "$copy.$$" 2>/dev/null &&
    mv -f "$copy.$$" "$copy" 2>/dev/null; then
    echo "$copy"
  else
    rm -f "$copy.$$" 2>/dev/null
  fi
  return 0
}

# The whole file runs only when the download of the script is complete.
main "$@"
