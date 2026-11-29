# Active layer in the status bar (Waybar, Polybar)

While Keyboard Forge runs, the keyboard's active layer is published on a Unix socket:
`$XDG_RUNTIME_DIR/keyboard-forge/layer.sock`. Every layer change arrives as one line; a new client
gets the latest one right away. The `keyboard-forge layer` subcommand reads it and prints it on stdout.

If Forge isn't running or the keyboard is unplugged, the line is "—" (class `disconnected`); the command
retries by itself every second, without repeating identical lines. If another Forge instance already owns
the socket, the second one doesn't take it over and publishes nothing (it says so on stderr).

To test without touching a real Forge: `KEYBOARD_FORGE_RUNTIME_DIR=<folder>` replaces `$XDG_RUNTIME_DIR`
for the sockets (layer and control), for `keyboard-forge layer` too. The demo (`--demo`) creates the sockets only when it is set.

With `keyboard-forge --background` Forge stays on without a window (that's how autostart launches it) and
publishes the layer; starting it a second time asks the first instance, on the control socket `control.sock`,
to open its window. See [background.md](background.md) for when closing the window keeps it running.
`just background` starts it too.

Options:

- `keyboard-forge layer`: prints the current line and exits (exit code 1 if Forge can't be reached).
- `--follow`: keeps running and prints every change.
- `--plain`: only the badge text, for bars that don't read JSON.

If Forge isn't installed, use the path of the built binary: `target/debug/keyboard-forge`
(or `target/release/keyboard-forge`), for example `/home/user/projects/keyboard-forge/target/debug/keyboard-forge`.
`just layer` builds and runs the command in `--follow` mode.

## Waybar

In `~/.config/waybar/config`:

```json
"modules-right": ["custom/keyboard-forge"],
"custom/keyboard-forge": {
    "exec": "keyboard-forge layer --follow",
    "return-type": "json",
    "format": "⌨ {}"
}
```

The JSON line has `text`, `tooltip` and `class`. The class is `layer-N` (N = layer index) or
`disconnected`; in `~/.config/waybar/style.css`:

```css
#custom-keyboard-forge.layer-0 { color: #ffffff; }
#custom-keyboard-forge.layer-1 { color: #0075ff; }
#custom-keyboard-forge.disconnected { opacity: 0.5; }
```

## Polybar

```ini
[module/keyboard-forge]
type = custom/script
exec = keyboard-forge layer --follow --plain
tail = true
format-prefix = "⌨ "
```

## Overlay

The overlay (the keyboard of the active layer at the bottom centre of the screen, Wayland with layer-shell
only) is off at first. It is turned on and off with a command sent to the instance already running
(also in `--background`); when on, it stays visible on every layer, base included, while the keyboard
is plugged in. Its state is saved in the settings and survives a restart.

```sh
keyboard-forge overlay --toggle   # flip
keyboard-forge overlay --show     # turn on
keyboard-forge overlay --hide     # turn off
```

If Forge isn't running the command prints a message on stderr, exits with code 1 and doesn't start
one. Example for Hyprland, in `~/.config/hypr/hyprland.conf`:

```
bind = SUPER, K, exec, keyboard-forge overlay --toggle
```

If the program isn't installed in the `PATH` (`~/.local/bin`), use the full path, for example
`exec, /path/to/keyboard-forge/target/debug/keyboard-forge overlay --toggle`; from the repository there is also `just overlay`.
