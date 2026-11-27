//! Smoke test: renders every screen and every forced state off-screen in demo
//! mode, and checks that nothing panics. Never talks to a real keyboard.

use std::path::PathBuf;
use std::process::Command;

// Copied from the top of `src/main.rs` (the binary does not expose them).
const SCREENS: &[&str] = &["live", "edit", "heatmap", "settings", "logs", "smart-layers", "macro", "combo", "firmware", "versions"];
const STATES: &[&str] = &[
    "none", "signin", "fatal", "flash-build", "flash-build-error", "flash-source-error", "flash-reset", "flash-pick",
    "flash-writing", "flash-done", "flash-error", "picker", "picker-search", "picker-overlay", "picker-listen", "sample-data",
    "layout-loading", "layout-failed",
];

fn cases() -> Vec<(String, Vec<&'static str>)> {
    let mut v: Vec<(String, Vec<&'static str>)> = Vec::new();
    for s in SCREENS {
        v.push((format!("open-{s}"), vec!["--open", s]));
    }
    for s in STATES {
        v.push((format!("state-{s}"), vec!["--demo-state", s]));
    }
    v.push(("edit-select-key".into(), vec!["--open", "edit", "--select-key", "0"]));
    v.push(("demo-edit".into(), vec!["--demo-edit"]));
    v.push(("glass-dark".into(), vec![]));
    v.push(("glass-keys-dark".into(), vec!["--demo-edit"]));
    v.push(("glass-heatmap-dark".into(), vec!["--open", "heatmap"]));
    // Heatmap con il pannello dei consigli (dati demo).
    v.push(("glass-heatmap-advice-light".into(), vec!["--open", "heatmap"]));
    v.push(("glass-selected".into(), vec!["--demo-edit", "--select-key", "14"]));
    v.push(("glass-inspector-light".into(), vec!["--demo-edit", "--select-key", "14", "--demo-state", "inspector-tap"]));
    v.push(("glass-inspector-dark".into(), vec!["--demo-edit", "--select-key", "18", "--demo-state", "inspector-hold"]));
    v.push(("glass-inspector-double".into(), vec!["--demo-edit", "--select-key", "14", "--demo-state", "inspector-double"]));
    v.push(("glass-inspector-color".into(), vec!["--demo-edit", "--select-key", "5", "--demo-state", "inspector-color"]));
    v.push(("glass-picker-search".into(), vec!["--demo-edit", "--select-key", "14", "--demo-state", "picker-search"]));
    v.push(("glass-picker-overlay".into(), vec!["--demo-edit", "--select-key", "19", "--demo-state", "picker-overlay"]));
    v.push(("glass-key-overlay".into(), vec!["--demo-edit", "--select-key", "19", "--demo-state", "inspector-tap"]));
    v.push(("glass-picker-listen".into(), vec!["--demo-edit", "--select-key", "14", "--demo-state", "picker-listen"]));
    for (name, state) in [
        ("glass-start-light", "start"),
        ("glass-start-dark", "start"),
        ("glass-start-empty", "start-empty"),
        ("glass-fatal-light", "fatal"),
        ("glass-fatal-dark", "fatal"),
        ("glass-flash-build", "flash-build"),
        ("glass-flash-reset", "flash-reset"),
        ("glass-flash-pick", "flash-pick"),
        ("glass-flash-writing", "flash-writing"),
        ("glass-flash-done", "flash-done"),
        ("glass-flash-error-light", "flash-error"),
        ("glass-flash-error-dark", "flash-error"),
        ("glass-flash-source-error", "flash-source-error"),
        ("glass-flash-build-error", "flash-build-error"),
        ("glass-dock-menu", "dock-menu"),
        ("glass-layers-light", "layers"),
        ("glass-layers-dark", "layers"),
        ("glass-layers-rename", "layers-rename"),
        ("glass-layers-confirm", "layers-confirm"),
        ("glass-library-macros-light", "library-macros"),
        ("glass-library-macro-edit-dark", "library-macro-edit"),
        ("glass-library-tapdance", "library-tapdance"),
        ("glass-library-combos", "library-combos"),
        ("glass-library-colors-dark", "library-colors"),
        ("glass-library-settings-light", "library-settings"),
        ("glass-layout-loading", "layout-loading"),
        ("glass-layout-failed-dark", "layout-failed"),
        ("glass-palette-light", "palette"),
        ("glass-palette-dark", "palette"),
        ("glass-palette-search", "palette-search"),
        ("glass-sheet-versions", "sheet-versions"),
        ("glass-sheet-logs-dark", "sheet-logs"),
        ("glass-sheet-smart-layers", "sheet-smart-layers"),
        ("glass-sheet-settings-dark", "sheet-settings"),
        ("glass-sheet-settings-overlay", "sheet-settings-overlay"),
        ("glass-sheet-oryx", "sheet-oryx"),
        ("glass-sheet-settings-light", "sheet-settings"),
        // Vetro spento (FORGE_SOLID_GLASS=1, impostato qui sotto dal nome).
        ("glass-solid-light", "library-macros"),
        ("glass-solid-dark", "library-macros"),
    ] {
        v.push((name.into(), vec!["--demo-edit", "--demo-state", state]));
    }
    v
}

#[test]
fn every_screen_and_state_renders() {
    let dir: PathBuf = std::env::temp_dir().join(format!("keyboard-forge-screens-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut failures = Vec::new();
    for (name, extra) in cases() {
        let png = dir.join(format!("{name}.png"));
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_keyboard-forge"));
        // Le schermate restano in italiano qualunque sia la lingua di sistema.
        cmd.env("LC_ALL", "it_IT.UTF-8");
        if name.starts_with("glass-") && name.ends_with("-dark") {
            cmd.env("FORGE_SHOT_THEME", "dark");
        }
        if name.starts_with("glass-solid-") {
            cmd.env("FORGE_SOLID_GLASS", "1");
        }
        let out = cmd
            .arg("--demo")
            .args(&extra)
            .arg("--screenshot")
            .arg(&png)
            .output()
            .expect("cannot launch the binary");
        let stderr = String::from_utf8_lossy(&out.stderr);
        let mut problems = Vec::new();
        if !out.status.success() {
            problems.push(format!("exit status {:?}", out.status.code()));
        }
        if stderr.contains("panicked") {
            problems.push("panic".to_owned());
        }
        if stderr.contains("unknown state") || stderr.contains("unknown screen") || stderr.contains("Unknown option") {
            problems.push("option not recognised".to_owned());
        }
        match std::fs::read(&png) {
            Ok(b) if b.starts_with(b"\x89PNG\r\n\x1a\n") && b.len() > 8 => {}
            Ok(_) => problems.push("file is not a valid PNG or is empty".to_owned()),
            Err(e) => problems.push(format!("PNG missing ({e})")),
        }
        if !problems.is_empty() {
            failures.push(format!("[{name}] {}\n  stderr: {}", problems.join(", "), stderr.trim()));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        failures.is_empty(),
        "off-screen rendering failed (if every case fails, a GPU or a software rasteriser such as llvmpipe is probably missing):\n{}",
        failures.join("\n")
    );
}
