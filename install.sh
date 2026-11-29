#!/bin/sh
# Installs Keyboard Forge for the current user (release build).
#
#   sh install.sh                 build (or take the prebuilt binary of a release package), install binary, icon, menu entry, background at login, udev rule
#   sh install.sh --no-udev       skip the udev rule (the only step that needs sudo;
#                                 skipped anyway when a rule for ZSA, vendor 3297, exists)
#   sh install.sh --no-autostart  no start at login (and stops the background service)
#   sh install.sh --uninstall     remove what this script installed (not the udev rule)
#
# In a release package (keyboard-forge-vX.Y.Z-linux-x86_64.tar.gz) the binary is
# already built and sits next to this script: it is installed as is, no Rust needed.
#
# Files (XDG_DATA_HOME and XDG_CONFIG_HOME are respected):
#   ~/.local/bin/keyboard-forge
#   $XDG_DATA_HOME/icons/hicolor/scalable/apps/keyboard-forge.svg
#   $XDG_DATA_HOME/icons/hicolor/256x256/apps/keyboard-forge.png
#   $XDG_DATA_HOME/applications/keyboard-forge.desktop
#   $XDG_CONFIG_HOME/systemd/user/keyboard-forge.service (--background, with the graphical session)
#   or, when the graphical-session.target of systemd isn't active (run it from your desktop),
#   $XDG_CONFIG_HOME/autostart/keyboard-forge.desktop   (--background, XDG autostart)
#
# The systemd service is preferred: it works on compositors that ignore XDG autostart
# (Hyprland, Sway without dex/uwsm), starts right away and restarts after a crash.
set -e
APP_DIR=$(cd "$(dirname "$0")" && pwd)
DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
CONF="${XDG_CONFIG_HOME:-$HOME/.config}"
BIN_DIR="$HOME/.local/bin"
BIN="$BIN_DIR/keyboard-forge"
SVG="$DATA/icons/hicolor/scalable/apps/keyboard-forge.svg"
PNG="$DATA/icons/hicolor/256x256/apps/keyboard-forge.png"
MENU="$DATA/applications/keyboard-forge.desktop"
AUTO="$CONF/autostart/keyboard-forge.desktop"
UNIT_NAME=keyboard-forge.service
UNIT="$CONF/systemd/user/$UNIT_NAME"
RULE=/etc/udev/rules.d/50-keyboard-forge-zsa.rules

udev=1
autostart=1
uninstall=0
for arg in "$@"; do
    case "$arg" in
        --no-udev) udev=0 ;;
        --no-autostart) autostart=0 ;;
        --uninstall) uninstall=1 ;;
        -h|--help) sed -n '2,22p' "$0"; exit 0 ;;
        *) echo "Unknown option: $arg" >&2; exit 2 ;;
    esac
done

# A systemd user session whose graphical target is active right now (GNOME, KDE,
# compositors started through uwsm...). The target unit exists on every systemd
# system, but some sessions (Hyprland or Sway started directly) never activate it,
# and a service tied to it would then never start: those get the XDG entry.
has_systemd_session() {
    command -v systemctl >/dev/null 2>&1 &&
        systemctl --user is-active --quiet graphical-session.target >/dev/null 2>&1
}

remove_service() {
    if [ -f "$UNIT" ]; then
        systemctl --user disable --now "$UNIT_NAME" >/dev/null 2>&1 || true
        rm -f "$UNIT"
        systemctl --user daemon-reload >/dev/null 2>&1 || true
    fi
}

if [ "$uninstall" = 1 ]; then
    remove_service
    rm -f "$BIN" "$SVG" "$PNG" "$MENU" "$AUTO"
    echo "Keyboard Forge removed from $BIN_DIR, the icon folders, the menu and autostart."
    if [ -f "$RULE" ]; then
        echo "The udev rule was left in place. To remove it:"
        echo "  sudo rm $RULE && sudo udevadm control --reload-rules"
    fi
    exit 0
fi

# Release package: prebuilt binary next to this script and no sources to build.
if [ -x "$APP_DIR/keyboard-forge" ] && [ ! -f "$APP_DIR/Cargo.toml" ]; then
    SRC_BIN="$APP_DIR/keyboard-forge"
    echo "Installing the prebuilt binary from this package."
else
    sh "$APP_DIR/build.sh" --release
    SRC_BIN="$APP_DIR/target/release/keyboard-forge"
fi
mkdir -p "$BIN_DIR" "$(dirname "$SVG")" "$(dirname "$PNG")" "$(dirname "$MENU")"
install -m 0755 "$SRC_BIN" "$BIN"
install -m 0644 "$APP_DIR/assets/icon.svg" "$SVG"
install -m 0644 "$APP_DIR/assets/icon.png" "$PNG"

cat > "$MENU" <<EOF
[Desktop Entry]
Type=Application
Name=Keyboard Forge
Comment=Live layout, heatmap and flashing for ZSA keyboards
Exec="$BIN"
Icon=keyboard-forge
StartupWMClass=keyboard-forge
Terminal=false
Categories=Utility;
EOF

background_started=0
xdg_autostart=0
if [ "$autostart" = 0 ]; then
    remove_service
    rm -f "$AUTO"
# An installed service stays the way it starts (also when this runs outside the desktop).
elif has_systemd_session || { [ -f "$UNIT" ] && command -v systemctl >/dev/null 2>&1; }; then
    # One way to start at login only: the XDG entry would start a second copy.
    rm -f "$AUTO"
    mkdir -p "$(dirname "$UNIT")"
    cat > "$UNIT" <<EOF
[Unit]
Description=Keyboard Forge in background (layer socket, overlay, keyboard link)
PartOf=graphical-session.target
After=graphical-session.target

[Service]
Type=simple
ExecStart="$BIN" --background
# Ctrl+Q or "Quit" exit with 0 and stay off; a crash restarts it.
Restart=on-failure
RestartSec=3

[Install]
WantedBy=graphical-session.target
EOF
    systemctl --user daemon-reload
    systemctl --user enable "$UNIT_NAME" >/dev/null 2>&1
    # Restart so a new binary is the one running after an update.
    if has_systemd_session; then
        systemctl --user restart "$UNIT_NAME" && background_started=1
    fi
else
    mkdir -p "$(dirname "$AUTO")"
    cat > "$AUTO" <<EOF
[Desktop Entry]
Type=Application
Name=Keyboard Forge
Exec="$BIN" --background
X-GNOME-Autostart-enabled=true
EOF
    xdg_autostart=1
fi

if [ "$udev" = 1 ]; then
    if [ -f "$RULE" ] || grep -qsi 3297 /etc/udev/rules.d/*.rules /usr/lib/udev/rules.d/*.rules; then
        echo "A udev rule for ZSA keyboards is already installed."
    else
        echo "The keyboard permission rule is missing: asking for sudo to install it."
        sudo sh "$APP_DIR/install-udev-rules.sh"
    fi
fi

echo "Installed: $BIN"
if [ "$background_started" = 1 ]; then
    echo "Running in background now, and at every login ($UNIT_NAME)."
    echo "  status: systemctl --user status $UNIT_NAME   stop: systemctl --user stop $UNIT_NAME"
fi
if [ "$xdg_autostart" = 1 ]; then
    echo "Start at login: XDG autostart entry ($AUTO)."
    echo "  Hyprland, Sway and other compositors that ignore it: start it from their config instead,"
    echo "  for example in hyprland.conf: exec-once = $BIN --background"
fi
case ":$PATH:" in
    *":$BIN_DIR:"*) ;;
    *) echo "Note: $BIN_DIR isn't in PATH." ;;
esac
