#!/bin/sh
# Starts Keyboard Forge.
#
#   sh run-keyboard-forge.sh                 start Keyboard Forge
#   sh run-keyboard-forge.sh --install-menu  full install (same as install.sh)

# Uses target/release/keyboard-forge when it exists, otherwise target/debug.
set -e
APP_DIR=$(cd "$(dirname "$0")" && pwd)
BIN="$APP_DIR/target/release/keyboard-forge"
[ -x "$BIN" ] || BIN="$APP_DIR/target/debug/keyboard-forge"

if [ "$1" = "--install-menu" ]; then
    # One single menu entry: the one install.sh writes.
    exec sh "$APP_DIR/install.sh" --no-udev --no-autostart
fi

if [ ! -x "$BIN" ]; then
    echo "Keyboard Forge isn't built yet: run sh \"$APP_DIR/build.sh\" first ($BIN is missing)." >&2
    exit 1
fi

# Without the udev rule the keyboard can't be opened.
needs_rule=1
for dev in /sys/class/hidraw/hidraw*; do
    [ -e "$dev/device/uevent" ] || continue
    if grep -qi "HID_ID=0003:00003297" "$dev/device/uevent"; then
        node="/dev/$(basename "$dev")"
        if [ -r "$node" ] && [ -w "$node" ]; then needs_rule=0; fi
    fi
done
if [ "$needs_rule" = 1 ] && [ ! -f /etc/udev/rules.d/50-keyboard-forge-zsa.rules ]; then
    echo "Note: the keyboard permission rule isn't installed. If Keyboard Forge can't connect, run once:" >&2
    echo "  sudo sh \"$APP_DIR/install-udev-rules.sh\"" >&2
    echo "then unplug and replug the keyboard." >&2
fi

exec "$BIN" "$@"
