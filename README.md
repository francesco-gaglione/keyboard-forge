<p align="center">
  <img src="assets/icon.svg" alt="Keyboard Forge icon" width="112" height="112">
</p>

<h1 align="center">Keyboard Forge</h1>

<p align="center">
  <b>Edit your ZSA Voyager layout on your own computer and flash it in one step.</b><br>
  Keys, holds, tap dances, macros, combos, colours and firmware settings, built with QMK locally.
  No Oryx round trip, no browser.
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue"></a>
  <img alt="Platform: Linux" src="https://img.shields.io/badge/platform-Linux-informational">
  <img alt="Written in Rust with egui" src="https://img.shields.io/badge/Rust-egui-orange">
</p>

<p align="center">
  <img src="docs/screenshots/editor-dark.png" alt="Keyboard Forge editor: layers on the left, the Voyager layout in the middle, key inspector on the right" width="860">
</p>

<p align="center">
  <a href="#try-it-without-a-keyboard">Try the demo</a> ·
  <a href="#installing">Install</a> ·
  <a href="#features">Features</a> ·
  <a href="#keyboard-shortcuts">Shortcuts</a>
</p>

## Why

Changing one key on a ZSA keyboard usually means: open Oryx in the browser,
edit, wait for the cloud build, download the firmware, open the flashing tool,
flash. Keyboard Forge does the whole loop in one window: pick a key, change it,
press **Ctrl+Shift+F**, tap the reset button. The firmware is built on your
machine with ZSA's QMK fork, and your layout lives in a file on your disk.

## Features

- **Full layout editor**: tap, hold, double tap and tap dance per key; macros
  step by step; combos; per-key and per-layer colours.
- **Firmware settings**: auto shift, RGB timeout, animations.
- **Build and flash in one step**: QMK build on your machine, then DFU flash
  with a real progress bar. You can also flash a firmware file downloaded
  from Oryx.
- **Start from your Oryx layout**: import it once, keep editing offline.
- **Live view**: see the active layer and the keys you press, and switch
  layers from the computer.
- **Typing heatmap with advice**: see which keys you really use and which
  ones are worth swapping.
- **On-screen layer overlay** (Wayland, layer-shell) and **active layer in
  Waybar / Polybar**, from a small background service.
- **Keyboard-first UI**: command palette (Ctrl+K) with every shortcut, dark
  and light theme, English and Italian.

## Try it without a keyboard

Demo mode runs on sample data and never talks to a keyboard:

```sh
git clone https://github.com/francesco-gaglione/keyboard-forge.git
cd keyboard-forge
cargo run --release -- --demo
```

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

Taken in demo mode (`cargo run -- --demo`).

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

> **Not affiliated with or endorsed by ZSA Technology Labs.** ZSA, Voyager,
> Oryx and Keymapp are trademarks of their respective owners, used here only
> to describe compatibility. This is an independent project that talks to ZSA
> keyboards and to the Oryx layout service; it contains no code from ZSA's
> applications. Oryx has no documented public API: the app reads your own
> layouts the way the Oryx website does, and may stop working if Oryx changes.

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

### From a release (no Rust needed)

Download `keyboard-forge-<version>-linux-x86_64.tar.gz` from the
[latest release](https://github.com/francesco-gaglione/keyboard-forge/releases/latest), then:

```sh
tar xzf keyboard-forge-*-linux-x86_64.tar.gz
cd keyboard-forge-*-linux-x86_64
sh install.sh
```

It installs the prebuilt binary with the same steps and options as below.
Building firmware from your edits still needs QMK (see
[Requirements](#requirements)).

### From source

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

After `install.sh`, Keyboard Forge keeps running without a window (a systemd
user service, or an XDG autostart entry): it stays connected to the keyboard,
publishes the active layer for status bars and shows the overlay when it is on.
Starting the app again opens its window. Toggle the overlay from a compositor
key binding:

```
# ~/.config/hypr/hyprland.conf
bind = SUPER, K, exec, keyboard-forge overlay --toggle
```

How it starts, how to control the service and how closing the window behaves:
[docs/background.md](docs/background.md). Waybar and Polybar modules:
[docs/layer-bar.md](docs/layer-bar.md).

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

## Contributing

Bug reports and ideas are welcome in the
[issues](https://github.com/francesco-gaglione/keyboard-forge/issues): the
bug template asks for the keyboard, the distribution and the compositor, which
is usually what it takes to reproduce a problem. If you own a Moonlander,
ErgoDox EZ or Planck EZ and try the app on it, a report of what works and what
doesn't is especially useful (building and flashing were never tried there:
read [Status and limits](#status-and-limits) first).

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
