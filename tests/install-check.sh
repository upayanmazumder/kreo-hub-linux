#!/usr/bin/env bash
# Compares an installed tree with the file list in docs/spec/install-layout.md.
#
# Usage: tests/install-check.sh <DESTDIR><PREFIX>
# Run it from the repository root. It exits 1 and prints a diff when the files differ.

set -euo pipefail

if [ "$#" -ne 1 ] || [ ! -d "$1" ]; then
    echo "Usage: tests/install-check.sh <DESTDIR><PREFIX>" >&2
    exit 2
fi
root="$1"
spec=docs/spec/install-layout.md

# The spec lists these files, but the issues that add them are still open.
# Issue #9 adds kreo-hub-settings. Remove its line from here in that pull request.
pending=(
    bin/kreo-hub-settings
)

# The list runs from the first bullet to "The source files live in".
expected="$(
    awk '/^The source files live in/ { exit } /^- `/ { print }' "$spec" |
        grep -o '`[^`]*/[^`]*`' |
        tr -d '`' |
        while IFS= read -r path; do
            case "$path" in
            */...)
                # A directory entry such as share/kreo-hub-linux/contrib/... holds every file of
                # the same directory in the repository.
                dir="${path%/...}"
                source="${dir##*/}"
                if [ -d "$source" ]; then
                    find "$source" -type f | sed "s#^#${dir%"$source"}#"
                fi
                ;;
            *) printf '%s\n' "$path" ;;
            esac
        done |
        grep -vxF -f <(printf '%s\n' "${pending[@]}") |
        LC_ALL=C sort
)"

if [ -z "$expected" ]; then
    echo "Found no files in $spec." >&2
    exit 1
fi

installed="$(cd "$root" && find . -type f -o -type l | sed 's#^\./##' | LC_ALL=C sort)"

if ! diff -u --label "$spec" --label "$root" <(printf '%s\n' "$expected") <(printf '%s\n' "$installed"); then
    echo "The installed files differ from $spec." >&2
    exit 1
fi

unit="$root/lib/systemd/user/kreo-hub.service"
if ! grep -qx 'ExecStart=/.*/bin/kreo-hubd' "$unit"; then
    echo "$unit does not start kreo-hubd from the install prefix." >&2
    exit 1
fi

echo "The installed files match $spec."
