#!/bin/sh
# Usage: release-notes.sh <version>
# Prints the entry of <version> in CHANGELOG.md without its heading. The
# result is the body of the GitHub release. A release page has no folder, so
# each relative link becomes a link at the tag v<version>.
# Exit codes: 0, 1 (no entry or no docs/releases/<version>.md), 2 (usage).
set -eu

if [ $# -ne 1 ] || [ -z "$1" ]; then
    echo "usage: release-notes.sh <version>" >&2
    exit 2
fi
version=$1
root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
page=docs/releases/$version.md
base=https://github.com/AlexGavrilov939/spec-dna/blob/v$version

# The entry ends at the next entry or at the link lines of the file. Another
# link definition of an entry stays in it.
notes=$(awk -v h="## [$version] " '
    index($0, h) == 1 { s = 1; next }
    s && (/^## / || /^\[(Unreleased|[0-9]+\.[0-9]+\.[0-9]+)\]: /) { exit }
    s
' "$root/CHANGELOG.md")

if [ -z "$notes" ]; then
    echo "release-notes: CHANGELOG.md has no entry for $version" >&2
    exit 1
fi
if [ ! -f "$root/$page" ]; then
    echo "release-notes: there is no $page" >&2
    exit 1
fi

# An anchor alone points into CHANGELOG.md. A target with a scheme, such as
# `https:`, stays: it is marked with a line of control, then restored.
mark=$(printf '\001')
printf '%s\n' "$notes" |
    sed -e 's|](<\([^>]*\)>)|](\1)|g' \
        -e 's|](#|](CHANGELOG.md#|g' \
        -e "s|](\\([A-Za-z][A-Za-z0-9+.-]*:\\)|]$mark\\1|g" \
        -e "s|](\\([^)]*\\))|]($base/\\1)|g" \
        -e "s|]$mark|](|g"
