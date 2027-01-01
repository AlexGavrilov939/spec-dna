#!/usr/bin/env bash
# Proves `spec-dna adopt --system` with the real LikeC4. It builds a tree of 3
# parts in a temporary folder, writes the draft of the system model, builds the
# model with `spec-dna system build` (LikeC4 1.62.0), and fails if the run fails
# or if the export has no element for a part. The job Self-check of
# .github/workflows/ci.yml runs it after the step that builds the system model.
#
# Usage: scripts/system-draft-check.sh BINARY
#
# SPEC_DNA_LIKEC4 names a LikeC4 executable, as it does for `system build`.
set -euo pipefail

die() {
  echo "system-draft-check: $*" >&2
  exit 1
}

[ $# -eq 1 ] || die "usage: scripts/system-draft-check.sh BINARY"
bin=$1
[ -f "$bin" ] || die "no file: $bin"
case $bin in
  /*) ;;
  *) bin=$PWD/$bin ;;
esac

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# The folder name is the name of the system, so it is fixed.
dir=$work/shop
mkdir -p "$dir/api" "$dir/web" "$dir/worker"
cd "$dir"
git init -q
printf '/.spec-dna/\n' >.gitignore
printf 'module shop/api\n' >api/go.mod
printf '{"name": "web"}\n' >web/package.json
printf 'FROM scratch\n' >worker/Dockerfile

version=$("$bin" --version)
# The smallest configuration that `spec-dna` reads: the pin and one root.
printf 'spec-dna = "%s"\n\n[[roots]]\npath = "docs"\ntype = "mixed"\n' "${version#spec-dna }" >spec-dna.toml
"$bin" adopt --system --write || die "adopt --system --write failed"
printf '\n[system]\nlikec4 = "1.62.0"\n' >>spec-dna.toml
"$bin" system build || die "system build failed"

model=.spec-dna/system.json
for part in api web worker; do
  grep -Eq "\"id\": ?\"shop\\.$part\"" "$model" || die "the export has no element shop.$part"
  grep -Eq "\"paths\": ?\"$part/\\*\\*\"" "$model" || die "the element shop.$part has no paths"
done
echo "system-draft-check: ok"
