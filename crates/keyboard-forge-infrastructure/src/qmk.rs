//! Firmware builder: ZSA's QMK checkout and the ARM compiler, both kept in
//! the user's data folder (`<data>/keyboard-forge/qmk_firmware` and
//! `<data>/keyboard-forge/toolchain/*/bin`), driven through the `qmk` command.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use keyboard_forge_application::ports::{FirmwareBuilder, PortError, PortResult};
use keyboard_forge_domain::QmkSources;

/// Fixed keymap folder name inside QMK; the build result doesn't depend on it.
const KEYMAP: &str = "keyboard_forge";

pub struct QmkBuilder {
    /// Where the built firmware is copied.
    work_dir: PathBuf,
    /// `<data>/keyboard-forge`: holds `qmk_firmware` and `toolchain`.
    data_dir: PathBuf,
}

impl QmkBuilder {
    pub fn new(work_dir: PathBuf, data_dir: PathBuf) -> Self {
        Self { work_dir, data_dir }
    }

    fn on_path(program: &str) -> bool {
        std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).any(|d| d.join(program).is_file()))
            .unwrap_or(false)
    }

    fn qmk_home(&self) -> PathBuf {
        self.data_dir.join("qmk_firmware")
    }

    /// The compiler's `bin` folder (the first `toolchain/*/bin` that has gcc).
    fn toolchain_bin(&self) -> Option<PathBuf> {
        fs::read_dir(self.data_dir.join("toolchain"))
            .ok()?
            .flatten()
            .map(|e| e.path().join("bin"))
            .find(|b| b.join("arm-none-eabi-gcc").is_file())
    }

    /// What is missing to build, or the paths to use.
    fn requirements(&self) -> Result<(PathBuf, PathBuf), String> {
        if !Self::on_path("qmk") {
            return Err("The `qmk` command isn't installed (https://docs.qmk.fm), so the firmware can't be built.".into());
        }
        let home = self.qmk_home();
        if !home.join("keyboards").is_dir() {
            return Err(format!("ZSA's QMK folder is missing: expected it at {}", home.display()));
        }
        let bin = self.toolchain_bin().ok_or_else(|| {
            format!("The ARM compiler is missing: expected arm-none-eabi-gcc in {}/*/bin", self.data_dir.join("toolchain").display())
        })?;
        Ok((home, bin))
    }
}

fn last_lines(text: &str, n: usize) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

fn io(path: &Path, e: std::io::Error) -> PortError {
    PortError::new(format!("{}: {e}", path.display()))
}

impl FirmwareBuilder for QmkBuilder {
    fn check(&self) -> Result<String, String> {
        let (home, _) = self.requirements()?;
        Ok(format!("QMK in {}", home.display()))
    }

    fn build(&self, keyboard: &str, sources: &QmkSources, log: &mut dyn FnMut(String)) -> PortResult<PathBuf> {
        let (home, bin) = self.requirements().map_err(PortError::new)?;
        let dir = home.join("keyboards").join(keyboard).join("keymaps").join(KEYMAP);
        fs::create_dir_all(&dir).map_err(|e| io(&dir, e))?;
        let files = [
            ("keymap.c", &sources.keymap_c),
            ("config.h", &sources.config_h),
            ("rules.mk", &sources.rules_mk),
            ("keymap.json", &sources.keymap_json),
            ("i18n.h", &sources.i18n_h),
        ];
        for (name, text) in files {
            fs::write(dir.join(name), text).map_err(|e| io(&dir.join(name), e))?;
        }

        let stem = format!("{}_{KEYMAP}", keyboard.replace('/', "_"));
        let built = home.join(".build").join(format!("{stem}.bin"));
        let _ = fs::remove_file(&built);

        log("Building the firmware with QMK (this can take a minute) ...".into());
        let path = std::env::join_paths(
            std::iter::once(bin).chain(std::env::var_os("PATH").iter().flat_map(std::env::split_paths)),
        )
        .map_err(|e| PortError::new(e.to_string()))?;
        let out = Command::new("qmk")
            .args(["compile", "-kb", keyboard, "-km", KEYMAP])
            .current_dir(&home)
            .env("PATH", path)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| PortError::new(format!("qmk: {e}")))?;

        // `qmk` exits with an error when `dfu-suffix` is missing even though the
        // compilation worked, so success is judged by the new `.bin` existing
        // (the old one was deleted above). The flasher takes a `.bin` without
        // the DFU signature.
        if !built.is_file() {
            let mut text = String::from_utf8_lossy(&out.stdout).to_string();
            text.push_str(&String::from_utf8_lossy(&out.stderr));
            return Err(PortError::new(format!("qmk compile failed:\n{}", last_lines(&text, 12))));
        }
        fs::create_dir_all(&self.work_dir).map_err(|e| io(&self.work_dir, e))?;
        let target = self.work_dir.join(format!("{stem}.bin"));
        fs::copy(&built, &target).map_err(|e| io(&built, e))?;
        log(format!("Built {}", target.display()));
        Ok(target)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn keeps_last_lines() {
        assert_eq!(super::last_lines("a\n\nb\nc\n", 2), "b\nc");
    }
}
