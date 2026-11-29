# Running in background

Keyboard Forge can keep running without a window. In background it stays
connected to the keyboard and:

- publishes the active layer for status bars (Waybar, Polybar);
- shows the overlay, the layout of the active layer at the bottom of the
  screen, when it is on;
- answers `keyboard-forge overlay` and opens its window when you start the
  app again.

## How it starts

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

## Controlling the service

```sh
systemctl --user status keyboard-forge      # is it running?
systemctl --user stop keyboard-forge        # stop it until the next login
systemctl --user start keyboard-forge       # start it again
systemctl --user disable keyboard-forge     # don't start at login any more
journalctl --user -u keyboard-forge -f      # its messages
```

## Window and background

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

## Overlay and status bar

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
[layer-bar.md](layer-bar.md) (ready-made
configurations).
