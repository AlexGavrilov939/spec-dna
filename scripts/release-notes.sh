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

# The entry ends at the next entry or at the link lines of the file.
notes=$(awk -v h="## [$version] " '
    index($0, h) == 1 { s = 1; next }
    s && (/^## / || /^\[[^]]*\]: /) { exit }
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

# A target with a colon has a scheme. An anchor alone points into CHANGELOG.md.
printf '%s\n' "$notes" |
    sed -e 's|](#|](CHANGELOG.md#|g' -e "s|](\\([^):]*\\))|]($base/\\1)|g"
