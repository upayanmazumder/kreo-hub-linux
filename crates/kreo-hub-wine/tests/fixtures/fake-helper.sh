#!/bin/sh
# Replaces kreo-hub-helper.exe in the helper tests.
# A no-keyboard file in the prefix makes tray and read exit 3.
invalid() {
    echo "kreo-hub-helper: invalid command or argument." >&2
    exit 2
}
no_keyboard() {
    [ -e "$WINEPREFIX/no-keyboard" ]
}
case "$*" in
    tray)
        if no_keyboard; then exit 3; fi
        ;;
    status) echo ready ;;
    read)
        if no_keyboard; then exit 3; fi
        echo "4 -1"
        ;;
    show)
        echo "Kreo KB Hub is not running." >&2
        exit 1
        ;;
    wait-device) ;;
    "open macros") ;;
    "preset lighting 2") ;;
    "preset audio "*) invalid ;;
    "tune "*) exec tail -f /dev/null ;;
    toggle-audio)
        echo "Kreo KB Hub controls are unavailable. Check that the Hub runs and the Swarm 75 is connected." >&2
        exit 1
        ;;
    *) invalid ;;
esac
