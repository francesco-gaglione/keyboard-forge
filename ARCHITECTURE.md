# Keyboard Forge architecture

Clean architecture in six crates (plus the binary); dependencies point inwards only, and the
compiler enforces it (each crate lists only what it may use).

```
            keyboard-forge-glass (egui + eframe, glass look)       keyboard-forge-overlay (layer badge, Wayland, no egui)
                       |                                                  |
                       v                                                  v
          keyboard-forge-presentation (UI logic, no egui)   keyboard-forge-infrastructure (USB, Oryx, files, X11)
                       \                                /
                        v                              v
                     keyboard-forge-application (use cases + ports)
                                   |
                                   v
                      keyboard-forge-domain (entities + rules)
```

* **domain** — plain Rust, no dependencies: USB tables, keyboard models and
  geometry, layouts and key classification, heatmap, smart-layer rule,
  flashing plans, settings. Unit tested.
* **application** — `Forge`, the core. Ports (traits) in `ports.rs`; one
  module per feature in `use_cases/`. Adapters report from their threads
  through a channel; `Forge::pump()` applies everything on the UI thread.
  Tested with fake adapters.
* **infrastructure** — adapters: sysfs scanner, hidraw link + wire protocol,
  DFU (nusb) and HalfKay flashers, Oryx client (curl), JSON stores, active window
  (X11, Hyprland), start at login (XDG entry or systemd user service), layer socket (`layer_socket.rs`, `LayerPublisher`; line format injected by `main.rs`, see `docs/layer-bar.md`), demo stand-ins, and placeholder hooks.
* **presentation** — UI logic without egui, shared by every interface:
  `Mode`, flash steps, problem and version texts, the text catalogue (`i18n/`: `Lang`, one module per language with exhaustive matches; for now log sentences `log_text(&LogEvent, Lang)` and flash phases `flash_phase_text(&FlashPhase, Lang)`), layer index
  rules, picker search, commands and shortcuts, library and macro-edit rules, dock, inspector position. Depends only on domain and application (and libc for
  local time). Unit tested.
* **glass** — the only interface: egui (eframe, wgpu) with GPU blur glass
  panes (`gpu.rs`), solid fallback (`mode.rs`, `GlassMode`), light/dark tokens
  and contrast tests (`style.rs`), symbol fonts (`fonts.rs`, assets in
  `assets/fonts/`). One workspace: keyboard tiles (`keys.rs`), mode switch,
  layer rail, floating inspector, key picker, Library drawer (macros, tap
  dances, combos, colours, keyboard settings), dock, flash sheet, other sheets
  (`sheets.rs`), command palette (`palette.rs`), start screen. `app.rs` owns
  the state (texts are translated at draw time with `Lang::It`; the fatal sheet keeps the `LogEvent`) and the 50 ms polling of the core. Views never touch the core:
  they return events that `app.rs` applies after drawing. Depends on
  egui/wgpu, presentation, application, domain; never on infrastructure.
  Interface texts come from the presentation catalog (`i18n`, language in `GlassApp.lang`). Themes come from `Settings.theme`
  (`System` follows egui); screenshots: `FORGE_SHOT_THEME=dark`.
* **overlay** — badge with the active layer in a screen corner: `behavior.rs` (pure show/hide rules,
  `OverlayConfig`, time passed in, tested), `render.rs` (CPU pill + text with ab_glyph, DejaVu Sans, tested),
  `wayland.rs` (wlr-layer-shell via smithay-client-toolkit, `wl_shm`, empty input region, no keyboard focus).
  Own thread and own Wayland connection; fed by an `OverlayPublisher` (`LayerPublisher`: `publish` for the layer, `publish_view` with a `LiveView` = model, layer, pressed keys, layout in an `Arc` replaced only when it changes; the layout is the one Live shows, loaded else draft; the figure is built by `presentation::overlay_picture::build`). Depends only on
  presentation and application (never on egui or infrastructure). Started by `main.rs` next to the layer socket
  (real run; demo only with `KEYBOARD_FORGE_RUNTIME_DIR`); without `WAYLAND_DISPLAY` or layer-shell it logs once and stays off.
  `KEYBOARD_FORGE_DEMO_CYCLE=1` makes the demo change layer every 2 s.
* **src/main.rs** — composition root: picks adapters (real or `--demo`); `--background` keeps the core alive without a window and `control.sock` (`control_socket.rs`) gives single instance (a second launch sends `show`).

## Adding a feature
1. Rules/data → `keyboard-forge-domain` (with tests).
2. If it needs the outside world → a trait in `application/src/ports.rs`,
   an adapter in `keyboard-forge-infrastructure`, wired in `src/main.rs`.
3. Use case → a new module in `application/src/use_cases/` (`impl Forge`).
4. Screen → its rules in `keyboard-forge-presentation` (tested), the drawing in
   a module of `keyboard-forge-glass/src/`; views return events that `app.rs`
   applies after drawing.

Ready hooks: `ApiServer` (local API compatible with ZSA's Keymapp API, gRPC port 50051) and
`UpdateChecker`: implement them and swap the adapter in `main.rs`.

## Building
Needs Rust and a C compiler (gcc or clang): `sh build.sh` or `cargo build`.

Run: `cargo run` · demo without a keyboard: `cargo run -- --demo` ·
picture: `cargo run -- --demo --screenshot shot.png` (off-screen with
egui_kittest; needs a GPU or a software rasteriser; `--open <screen>`,
`--select-key <n>` and `--demo-state <state>` pick what is shown, see the top
of `src/main.rs`) · tests: `cargo test --workspace` ·
flash a file chosen up front (written as soon as the keyboard is in reset mode):
`cargo run -- --flash firmware.bin`.

Building firmware from edits needs the `qmk` command, ZSA's QMK checkout in
`<data>/keyboard-forge/qmk_firmware` and the ARM compiler in
`<data>/keyboard-forge/toolchain/*/bin` (`<data>` is `$XDG_DATA_HOME` or
`~/.local/share`). Slow test that builds the editor showcase with QMK:
`cargo test -p keyboard-forge-infrastructure -- --ignored`.

## Editing the layout
The Modifica mode changes keys in a local draft (use cases in
`application/src/use_cases/editor.rs`, rules in `domain/src/editing.rs`).
`domain/src/qmk_source.rs` turns the draft into the five QMK source files
(`keymap.c`, `config.h`, `rules.mk`, `keymap.json`, `i18n.h`), verified byte for
byte against an Oryx export (not kept in the repository). «Esporta…» writes them into a folder; «Compila e flasha»
compiles them with QMK (`infrastructure/src/qmk.rs`) and flashes the result.
Oryx can't receive changes from Keyboard Forge.

## Connecting to a keyboard
Linux only lets programs open keyboards with a udev rule (ZSA's Keymapp needs one too). Install it once with `sudo sh install-udev-rules.sh`
and replug the keyboard. Start the app with `sh run-keyboard-forge.sh`
(`--install-menu` runs `install.sh` without udev and autostart). `sh build.sh --release` builds
`target/release/keyboard-forge` (thin LTO, stripped), which `run-keyboard-forge.sh` prefers over the debug one.
`sh install.sh` installs for the user: binary in `~/.local/bin`, icon, menu entry, autostart with
`--background`, udev rule (sudo only if missing); options `--no-udev`, `--no-autostart`, `--uninstall`.
When opening fails, the start screen says which of these is the cause.
