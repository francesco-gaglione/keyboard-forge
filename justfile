# Keyboard Forge: comandi rapidi. `just` da solo mostra l'elenco.

default:
    @just --list

# Compila e avvia l'app (con la tastiera vera)
run *args: build
    sh run-keyboard-forge.sh {{args}}

# Avvia l'app collegandosi subito alla tastiera
connect: (run "--autoconnect")

# Avvia in modalità demo, senza tastiera (es. `just demo --demo-edit`)
demo *args: build
    ./target/debug/keyboard-forge --demo {{args}}

# Demo con il layout modificato
demo-edit: (demo "--demo-edit")

# Compila (debug)
build:
    sh build.sh --offline

# Le tre verifiche: build, clippy, test
check:
    cargo build --offline
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace --offline

# Segue il layer attivo di un Forge già avviato (stesso comando di Waybar)
layer: build
    ./target/debug/keyboard-forge layer --follow

# Accende/spegne la sovrimpressione di un Forge già avviato
overlay: build
    ./target/debug/keyboard-forge overlay --toggle

# Solo i test
test *args:
    cargo test --workspace --offline {{args}}

# Installa l'app (build di rilascio) e la lascia in background a ogni accesso
install *args:
    sh install.sh {{args}}

# Toglie quello che ha installato `just install` (non la regola udev)
uninstall:
    sh install.sh --uninstall

# Aggiunge «Keyboard Forge» al menu delle applicazioni
install-menu:
    sh run-keyboard-forge.sh --install-menu

# Installa la regola udev per la tastiera (chiede la password di sudo)
udev:
    sudo sh install-udev-rules.sh

# Opzioni della riga di comando
help: build
    ./target/debug/keyboard-forge --help

# Avvia in background, senza finestra (come l'avvio automatico); un secondo avvio la mostra
background: build
    ./target/debug/keyboard-forge --background
