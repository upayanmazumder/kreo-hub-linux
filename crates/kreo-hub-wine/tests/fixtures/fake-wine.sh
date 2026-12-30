#!/bin/sh
# Replaces wine in the helper tests. It runs the fake helper with sh.
# The real helper needs this environment, so the fake checks it.
if [ "$WINEDEBUG" != "-all" ] || [ "$WINEDLLOVERRIDES" != "mscoree,mshtml=" ] || [ -z "$WINEPREFIX" ]; then
    echo "fake-wine: missing Wine environment" >&2
    exit 9
fi
exec sh "$@"
