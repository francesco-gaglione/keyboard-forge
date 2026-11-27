# Layer attivo nella barra (Waybar, Polybar)

Con Keyboard Forge in esecuzione, il layer attivo della tastiera è pubblicato su un socket Unix:
`$XDG_RUNTIME_DIR/keyboard-forge/layer.sock`. Ogni cambio di layer arriva come una riga; chi si collega
riceve subito l'ultima. Il sottocomando `keyboard-forge layer` lo legge e lo stampa su stdout.

Se Forge non è avviato o la tastiera è scollegata, la riga è «—» (classe `disconnected`); il comando
riprova da solo ogni secondo, senza ripetere righe uguali. Se un'altra istanza di Forge possiede già il
socket, la seconda non lo ruba e non pubblica nulla (lo dice su stderr).

Per prove senza toccare un Forge vero: `KEYBOARD_FORGE_RUNTIME_DIR=<cartella>` sostituisce `$XDG_RUNTIME_DIR`
per i socket (layer e controllo), anche per `keyboard-forge layer`. La demo (`--demo`) crea i socket solo se è impostata.

Con `keyboard-forge --background` Forge resta acceso senza finestra (è così che parte l'avvio automatico) e
pubblica il layer; un secondo avvio chiede alla prima istanza, sul socket di controllo `control.sock`, di
aprire la finestra. Chiudere la finestra riporta in background. Si avvia anche con `just background`.

Opzioni:

- `keyboard-forge layer`: stampa la riga corrente e termina (codice 1 se Forge non è raggiungibile).
- `--follow`: resta in esecuzione e stampa ogni cambio.
- `--plain`: solo il testo del badge, per barre che non leggono JSON.

Se Forge non è installato, usa il percorso del binario compilato: `target/debug/keyboard-forge`
(o `target/release/keyboard-forge`), per esempio `/home/utente/progetti/keyboard-forge/target/debug/keyboard-forge`.
Con `just layer` si compila e si avvia il comando in modalità `--follow`.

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

La riga JSON ha `text`, `tooltip` e `class`. La classe è `layer-N` (N = indice del layer) oppure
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

## Sovrimpressione

La sovrimpressione (la tastiera del layer attivo in basso al centro, solo Wayland con layer-shell) è
spenta all'inizio. Si accende e si spegne con un comando rivolto all'istanza già in esecuzione
(anche in `--background`); acceso, resta visibile su tutti i layer, base compreso, finché la tastiera
è collegata. Lo stato si salva nelle impostazioni e sopravvive al riavvio.

```sh
keyboard-forge overlay --toggle   # inverte
keyboard-forge overlay --show     # accende
keyboard-forge overlay --hide     # spegne
```

Se Forge non è in esecuzione il comando scrive un messaggio su stderr, esce con codice 1 e non ne
avvia una. Esempio per Hyprland, in `~/.config/hypr/hyprland.conf`:

```
bind = SUPER, K, exec, keyboard-forge overlay --toggle
```

Se il programma non è installato nel `PATH` (`~/.local/bin`) si usa il percorso completo, per esempio
`exec, /percorso/keyboard-forge/target/debug/keyboard-forge overlay --toggle`; dal repository c'è anche `just overlay`.
