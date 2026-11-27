<p align="center">
  <img src="assets/icon.svg" alt="Keyboard Forge icon" width="128" height="128">
</p>

# Keyboard Forge

A desktop app (Rust, egui) to edit the layout of a ZSA Voyager keyboard on
your computer and flash it in one step: change keys, holds, tap dances,
macros, combos, key and layer colours and firmware settings (auto shift, RGB
timeout, animations), build the firmware with QMK, and write it to the
keyboard.

It also shows the live layout and the active layer, a typing heatmap, and can
switch layers from the computer.

> **Not affiliated with or endorsed by ZSA Technology Labs.** ZSA, Voyager,
> Oryx and Keymapp are trademarks of their respective owners, used here only
> to describe compatibility. This is an independent project that talks to ZSA
> keyboards and to the Oryx layout service; it contains no code from ZSA's
> applications. Oryx has no documented public API: the app reads your own
> layouts the way the Oryx website does, and may stop working if Oryx changes.

## Screenshots

<table>
<tr>
<td><img src="docs/screenshots/editor-dark.png" alt="Editor: layers on the left, the Voyager layout in the middle" width="420"><br><sub>Editor: layers on the left, the Voyager layout in the middle</sub></td>
<td><img src="docs/screenshots/inspector-light.png" alt="Key inspector: tap, hold, double tap and colour of a key" width="420"><br><sub>Key inspector: tap, hold, double tap and colour of a key</sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/macro-editor-dark.png" alt="Library: editing a macro step by step" width="420"><br><sub>Library: editing a macro step by step</sub></td>
<td><img src="docs/screenshots/heatmap-advice-light.png" alt="Heatmap with advice on keys to swap" width="420"><br><sub>Heatmap with advice on keys to swap</sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/flash-light.png" alt="Build and flash in one step" width="420"><br><sub>Build and flash in one step</sub></td>
<td><img src="docs/screenshots/palette-dark.png" alt="Command palette with every shortcut" width="420"><br><sub>Command palette with every shortcut</sub></td>
</tr>
</table>

Taken in demo mode (`cargo run -- --demo`), no keyboard needed.

## Status and limits

A personal project, shared as is. Experimental.

- **Tested on one Voyager, on Linux.** The code recognises the Moonlander,
  ErgoDox EZ and Planck EZ too, but building and flashing were only ever tried
  on a Voyager. Other keyboards and other systems are untested.
- **Flashing writes the keyboard's firmware.** The ZSA bootloader is never
  touched, so reset mode (the physical button) always stays reachable and you
  can flash again from Oryx. Still, keep another input device at hand the
  first time. There is no warranty (see [License](#license)).
- **Oryx can break it.** Layouts are downloaded through Oryx's undocumented
  API. If Oryx changes, downloading stops working until the app is updated.
- **Edits don't go back to Oryx.** A layout changed here lives on your
  computer and on the keyboard; Oryx keeps its own copy, and the two diverge.
- **Support.** Issues and pull requests are welcome, but there is no promise
  of an answer or a fix.

The interface is in English and Italian (from the system language, or from
the app settings).

## Requirements

- Linux (the only system it was tried on).
- Rust (from [rustup](https://rustup.rs)) and a C compiler (gcc or clang).
- To build firmware from your edits: the `qmk` command, ZSA's QMK fork in
  `~/.local/share/keyboard-forge/qmk_firmware` and an ARM GCC toolchain in
  `~/.local/share/keyboard-forge/toolchain/*/bin`. Without them you can still
  edit layouts, see the live layout and heatmap, and flash a firmware file
  downloaded from Oryx.
- For the on-screen layer overlay: a Wayland compositor with layer-shell
  (Hyprland, Sway, KDE Plasma...).

## Installing

```sh
git clone https://github.com/francesco-gaglione/keyboard-forge.git
cd keyboard-forge
sh install.sh
```

`install.sh` builds a release binary and installs, for your user only:

| What | Where |
|---|---|
| The program | `~/.local/bin/keyboard-forge` |
| Icon and application menu entry | `~/.local/share/icons/hicolor/…`, `~/.local/share/applications/keyboard-forge.desktop` |
| Start in background at login | `~/.config/systemd/user/keyboard-forge.service` (or `~/.config/autostart/keyboard-forge.desktop` without systemd, see below) |
| Keyboard permission rule (udev) | `/etc/udev/rules.d/50-keyboard-forge-zsa.rules`: the only step that asks for `sudo`, skipped if a rule for ZSA keyboards already exists |

After the udev rule is installed, unplug and replug the keyboard once.
`XDG_DATA_HOME` and `XDG_CONFIG_HOME` are respected. If `~/.local/bin`
isn't in your `PATH`, the script says so.

Options:

```sh
sh install.sh --no-udev        # don't install the udev rule
sh install.sh --no-autostart   # don't start at login (also stops and removes the background service)
sh install.sh --uninstall      # remove everything above except the udev rule (it prints how to remove that)
```

To update, pull and run `sh install.sh` again: it restarts the background
service, so the new version is the one running.

## Running in background

Keyboard Forge can keep running without a window. In background it stays
connected to the keyboard and:

- publishes the active layer for status bars (Waybar, Polybar);
- shows the overlay, the layout of the active layer at the bottom of the
  screen, when it is on;
- answers `keyboard-forge overlay` and opens its window when you start the
  app again.

### How it starts

`install.sh` picks one of two ways, never both:

1. **systemd user service**, when `graphical-session.target` is active in the
   session you install from (GNOME, KDE Plasma, compositors started through
   uwsm...). The service runs `keyboard-forge --background` together with the
   graphical session, starts right after the install, and restarts by itself
   if the program crashes. Run `install.sh` from a terminal inside your
   desktop, not over SSH or from a text console: there the target isn't
   active. Once installed, the service stays the chosen way on later
   installs.
2. **XDG autostart entry**, otherwise. Desktops that follow the XDG autostart
   standard start it at login. Some compositors ignore it (Hyprland or Sway
   started directly): there, start it from the compositor's config, as
   `install.sh` reminds you, for example in `~/.config/hypr/hyprland.conf`:

   ```
   exec-once = keyboard-forge --background
   ```

### Controlling the service

```sh
systemctl --user status keyboard-forge      # is it running?
systemctl --user stop keyboard-forge        # stop it until the next login
systemctl --user start keyboard-forge       # start it again
systemctl --user disable keyboard-forge     # don't start at login any more
journalctl --user -u keyboard-forge -f      # its messages
```

### Window and background

- Only one copy runs at a time. Starting Keyboard Forge again (from the menu or
  with `keyboard-forge`) opens the window of the copy already running.
- Closing the window keeps it in background if it was started with
  `--background`, or if the overlay is on. Otherwise closing the window quits.
- **Quit** (Ctrl+Q, the command palette or the dock menu) always quits. The
  service then stays off until the next login or `systemctl --user start`;
  only a crash restarts it.
- To try background mode by hand, without installing: `keyboard-forge --background`.

The setting "Start Keyboard Forge after login" in the app follows the way
`install.sh` chose: with the systemd service it runs
`systemctl --user enable|disable keyboard-forge` (turning it off doesn't stop
the copy running now), otherwise it adds or removes the XDG autostart entry.

### Overlay and status bar

The overlay is off at first. Turn it on and off from a running Keyboard Forge
(window or background), for example from a compositor key binding:

```sh
keyboard-forge overlay --toggle    # or --show, --hide
```

```
# ~/.config/hypr/hyprland.conf
bind = SUPER, K, exec, keyboard-forge overlay --toggle
```

Its state is saved and survives a restart. For the active layer in Waybar or
Polybar (`keyboard-forge layer --follow`), see
[docs/layer-bar.md](docs/layer-bar.md) (in Italian, with ready-made
configurations).

## Building from source

```sh
cargo build
cargo run -- --demo            # try it without a keyboard
sudo sh install-udev-rules.sh  # once, then replug the keyboard
sh run-keyboard-forge.sh       # run the build from this folder (warns if the udev rule is missing)
```

`sh build.sh --release` makes the release build that `install.sh` installs.
With [just](https://github.com/casey/just), `just` lists shortcuts for these
commands. See [ARCHITECTURE.md](ARCHITECTURE.md) for the crate layout and
[PROTOCOL.md](PROTOCOL.md) for how the app talks to the keyboard and to Oryx.

## Keyboard shortcuts

All of them are also in the command
palette, which shows each shortcut next to its command. They are defined in one
table, `SHORTCUTS` in `crates/keyboard-forge-presentation/src/commands.rs`.

| Shortcut | Action |
|---|---|
| Ctrl+K | Command palette |
| Ctrl+Shift+F | Build and flash (writing starts only once the keyboard is in reset) |
| Ctrl+O | Flash a firmware file |
| Ctrl+, | App settings |
| Ctrl+Q | Quit (closing the window keeps running in background while the overlay is on) |
| Esc | Close the open menu or sheet, then deselect the key |
| 1–9 | Show layer 1–9 |
| L | Open or close the Library |
| E / V / H | Edit / Live / Heatmap mode |
| N | Add a layer |

Single keys (letters and digits) work only in Edit mode and never while a text
field has focus: in Live and Heatmap you type on the keyboard to see it react,
so only Ctrl shortcuts and Esc are active there.

## License

Copyright (C) 2026 Francesco Pio Gaglione

Keyboard Forge is free software: you can redistribute it and/or modify it
under the terms of the GNU General Public License as published by the Free
Software Foundation, either version 3 of the License, or (at your option) any
later version. It is distributed WITHOUT ANY WARRANTY, without even the
implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See
[LICENSE](LICENSE) for the full text.

### Third-party parts

- **Fonts** in `assets/fonts/`, built into the program: DejaVu Sans (Bitstream
  Vera license, DejaVu changes in the public domain) and Noto Sans Symbols
  (SIL Open Font License 1.1). Their licenses are next to the fonts.
- **Rust libraries** (see `Cargo.lock`): each under its own license, all
  compatible with the GPL (mostly MIT and Apache-2.0).
- **Generated firmware sources.** The QMK sources the app writes include fixed
  boilerplate from Oryx-exported keymaps, which build on QMK
  (GPL-2.0-or-later). Firmware built from them includes QMK and is covered by
  QMK's license, not by this project's copyright.

ZSA, Voyager, Oryx and Keymapp are trademarks of their respective owners. This
project is not affiliated with or endorsed by ZSA Technology Labs.
