#!/bin/sh
# Installs the ZSA keyboard permission rule. The person runs it once, as root:
#   sudo sh install-udev-rules.sh
# then unplugs and replugs the keyboard.
set -e
cd "$(dirname "$0")"
if [ "$(id -u)" != "0" ]; then
    echo "Please run it with sudo: sudo sh install-udev-rules.sh" >&2
    exit 1
fi
install -m 0644 udev/50-keyboard-forge-zsa.rules /etc/udev/rules.d/50-keyboard-forge-zsa.rules
udevadm control --reload-rules
udevadm trigger
echo "Done. Unplug and replug your keyboard, then press Connect in Keyboard Forge."
