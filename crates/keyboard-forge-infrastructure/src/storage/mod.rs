//! Local data as small JSON files in the app's config folder:
//! `settings.json`, `account.json`, `smart_layers.json`, `heatmaps/<rev>.json`.
//! 
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use keyboard_forge_application::ports::{
    Account, AccountStore, Clock, FileWriter, FlashHistoryStore, FlashedVersion, HeatmapStore, LayoutDraftStore, PortError, PortResult,
    SettingsStore, SmartLayerStore,
};
use keyboard_forge_domain::Layout;
use keyboard_forge_domain::{Heatmap, LanguagePreference, OverlayAppearance, OverlayPosition, Settings, SmartLayerBinding, ThemePreference};
use serde::{Deserialize, Serialize};

pub struct JsonStore {
    dir: PathBuf,
    lock: Mutex<()>,
}

impl JsonStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into(), lock: Mutex::new(()) }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn read<T: for<'de> Deserialize<'de>>(&self, name: &str) -> Option<T> {
        let text = fs::read_to_string(self.dir.join(name)).ok()?;
        serde_json::from_str(&text).ok()
    }

    fn write<T: Serialize>(&self, name: &str, value: &T) -> PortResult<()> {
        let _guard = self.lock.lock().unwrap_or_else(|p| p.into_inner());
        let path = self.dir.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| PortError::new(format!("{}: {e}", parent.display())))?;
        }
        let text = serde_json::to_string_pretty(value).map_err(|e| PortError::new(e.to_string()))?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, text).map_err(|e| PortError::new(format!("{}: {e}", tmp.display())))?;
        fs::rename(&tmp, &path).map_err(|e| PortError::new(format!("{}: {e}", path.display())))
    }

    fn remove(&self, name: &str) -> PortResult<()> {
        let path = self.dir.join(name);
        let result = if path.is_dir() { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
        match result {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(PortError::new(format!("{}: {e}", path.display()))),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct SettingsDto {
    prompt_update_check: bool,
    update_check: bool,
    startup_minimized: bool,
    startup_autoconnect: bool,
    smart_layers_enabled: bool,
    api_enabled: bool,
    api_port: u16,
    pinned: bool,
    theme: String,
    language: String,
    reduce_motion: bool,
    solid_glass: bool,
    overlay_enabled: bool,
    overlay_position: String,
    overlay_width_percent: u8,
    overlay_opacity_percent: u8,
}

impl Default for SettingsDto {
    fn default() -> Self {
        SettingsDto::from(&Settings::default())
    }
}

impl From<&Settings> for SettingsDto {
    fn from(s: &Settings) -> Self {
        Self {
            prompt_update_check: s.prompt_update_check,
            update_check: s.update_check,
            startup_minimized: s.startup_minimized,
            startup_autoconnect: s.startup_autoconnect,
            smart_layers_enabled: s.smart_layers_enabled,
            api_enabled: s.api_enabled,
            api_port: s.api_port,
            pinned: s.pinned,
            theme: match s.theme {
                ThemePreference::System => "system",
                ThemePreference::Light => "light",
                ThemePreference::Dark => "dark",
            }
            .into(),
            language: match s.language {
                LanguagePreference::System => "system",
                LanguagePreference::It => "it",
                LanguagePreference::En => "en",
            }
            .into(),
            reduce_motion: s.reduce_motion,
            solid_glass: s.solid_glass,
            overlay_enabled: s.overlay_enabled,
            overlay_position: s.overlay_look.position.key().into(),
            overlay_width_percent: s.overlay_look.width_percent,
            overlay_opacity_percent: s.overlay_look.opacity_percent,
        }
    }
}

impl From<SettingsDto> for Settings {
    fn from(d: SettingsDto) -> Self {
        Settings {
            prompt_update_check: d.prompt_update_check,
            update_check: d.update_check,
            startup_minimized: d.startup_minimized,
            startup_autoconnect: d.startup_autoconnect,
            smart_layers_enabled: d.smart_layers_enabled,
            api_enabled: d.api_enabled,
            api_port: d.api_port,
            pinned: d.pinned,
            theme: match d.theme.as_str() {
                "light" => ThemePreference::Light,
                "dark" => ThemePreference::Dark,
                _ => ThemePreference::System,
            },
            language: match d.language.as_str() {
                "it" => LanguagePreference::It,
                "en" => LanguagePreference::En,
                _ => LanguagePreference::System,
            },
            reduce_motion: d.reduce_motion,
            solid_glass: d.solid_glass,
            overlay_enabled: d.overlay_enabled,
            overlay_look: OverlayAppearance {
                position: OverlayPosition::from_key(&d.overlay_position).unwrap_or_default(),
                width_percent: d.overlay_width_percent,
                opacity_percent: d.overlay_opacity_percent,
            }
            .clamped(),
        }
    }
}

impl SettingsStore for JsonStore {
    fn load(&self) -> Settings {
        self.read::<SettingsDto>("settings.json").map(Settings::from).unwrap_or_default()
    }

    fn save(&self, settings: &Settings) -> PortResult<()> {
        self.write("settings.json", &SettingsDto::from(settings))
    }
}

#[derive(Serialize, Deserialize)]
struct HeatmapDto {
    revision_id: String,
    enabled: bool,
    keys: Vec<Vec<u32>>,
    /// Missing in old files.
    #[serde(default)]
    pairs: Vec<PairDto>,
}

#[derive(Serialize, Deserialize)]
struct PairDto {
    from: (usize, usize),
    to: (usize, usize),
    count: u32,
}

fn heatmap_file(revision_id: &str) -> Option<String> {
    let safe: String = revision_id.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    (!safe.is_empty()).then(|| format!("heatmaps/{safe}.json"))
}

impl HeatmapStore for JsonStore {
    fn load(&self, revision_id: &str) -> Option<Heatmap> {
        let d: HeatmapDto = self.read(&heatmap_file(revision_id)?)?;
        let mut h = Heatmap::new(d.revision_id, 0, 0);
        h.enabled = d.enabled;
        h.keys = d.keys;
        h.pairs = d.pairs.into_iter().map(|p| ((p.from, p.to), p.count)).collect();
        Some(h)
    }

    fn save(&self, h: &Heatmap) -> PortResult<()> {
        let Some(name) = heatmap_file(&h.revision_id) else { return Ok(()) };
        self.write(&name, &HeatmapDto {
                revision_id: h.revision_id.clone(),
                enabled: h.enabled,
                keys: h.keys.clone(),
                pairs: h.pairs().map(|(from, to, count)| PairDto { from, to, count }).collect(),
            },
        )
    }

    fn clear(&self) -> PortResult<()> {
        self.remove("heatmaps")
    }
}

#[derive(Serialize, Deserialize, Clone)]
struct BindingDto {
    id: u64,
    app: String,
    layer: u8,
}

type BindingsFile = BTreeMap<String, Vec<BindingDto>>;

impl SmartLayerStore for JsonStore {
    fn load(&self, layout_id: &str) -> Vec<SmartLayerBinding> {
        self.read::<BindingsFile>("smart_layers.json")
            .and_then(|m| m.get(layout_id).cloned())
            .unwrap_or_default()
            .into_iter()
            .map(|b| SmartLayerBinding { id: b.id, app: b.app, layer: b.layer })
            .collect()
    }

    fn save(&self, layout_id: &str, bindings: &[SmartLayerBinding]) -> PortResult<()> {
        let mut all: BindingsFile = self.read("smart_layers.json").unwrap_or_default();
        all.insert(
            layout_id.to_string(),
            bindings.iter().map(|b| BindingDto { id: b.id, app: b.app.clone(), layer: b.layer }).collect(),
        );
        self.write("smart_layers.json", &all)
    }

    fn clear(&self) -> PortResult<()> {
        self.remove("smart_layers.json")
    }
}

#[derive(Serialize, Deserialize)]
struct AccountDto {
    token: String,
    username: String,
}

impl AccountStore for JsonStore {
    fn load(&self) -> Option<Account> {
        self.read::<AccountDto>("account.json").map(|a| Account { token: a.token, username: a.username })
    }

    fn save(&self, account: &Account) -> PortResult<()> {
        self.write("account.json", &AccountDto { token: account.token.clone(), username: account.username.clone() })
    }

    fn clear(&self) -> PortResult<()> {
        self.remove("account.json")
    }
}

fn layout_file(folder: &str, revision_id: &str) -> Option<String> {
    let safe: String = revision_id.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    (!safe.is_empty()).then(|| format!("{folder}/{safe}.json"))
}

fn draft_file(revision_id: &str) -> Option<String> {
    layout_file("drafts", revision_id)
}

fn flashed_file(revision_id: &str) -> Option<String> {
    layout_file("flashed", revision_id)
}

fn flashed_mark_file(revision_id: &str) -> Option<String> {
    layout_file("flashed-mark", revision_id)
}

fn base_file(revision_id: &str) -> Option<String> {
    layout_file("oryx", revision_id)
}

impl LayoutDraftStore for JsonStore {
    fn load(&self, revision_id: &str) -> Option<Layout> {
        let v: serde_json::Value = self.read(&draft_file(revision_id)?)?;
        crate::oryx::mapping::layout_from_json(&v).ok()
    }

    fn save(&self, draft: &Layout) -> PortResult<()> {
        let Some(name) = draft_file(&draft.revision.hash_id) else { return Ok(()) };
        self.write(&name, &crate::oryx::mapping::layout_to_json(draft))
    }

    fn clear(&self, revision_id: &str) -> PortResult<()> {
        match draft_file(revision_id) {
            Some(name) => self.remove(&name),
            None => Ok(()),
        }
    }

    fn load_flashed(&self, revision_id: &str) -> Option<Layout> {
        let v: serde_json::Value = self.read(&flashed_file(revision_id)?)?;
        crate::oryx::mapping::layout_from_json(&v).ok()
    }

    fn save_flashed(&self, layout: &Layout, mark: &str) -> PortResult<()> {
        let Some(name) = flashed_file(&layout.revision.hash_id) else { return Ok(()) };
        self.write(&name, &crate::oryx::mapping::layout_to_json(layout))?;
        match flashed_mark_file(&layout.revision.hash_id) {
            Some(mark_name) => self.write(&mark_name, &mark),
            None => Ok(()),
        }
    }

    fn load_flashed_mark(&self, revision_id: &str) -> Option<String> {
        self.read::<String>(&flashed_mark_file(revision_id)?)
    }

    fn clear_flashed(&self, revision_id: &str) -> PortResult<()> {
        if let Some(name) = flashed_mark_file(revision_id) {
            self.remove(&name)?;
        }
        match flashed_file(revision_id) {
            Some(name) => self.remove(&name),
            None => Ok(()),
        }
    }

    fn load_base(&self, revision_id: &str) -> Option<Layout> {
        let v: serde_json::Value = self.read(&base_file(revision_id)?)?;
        crate::oryx::mapping::layout_from_json(&v).ok()
    }

    fn save_base(&self, layout: &Layout) -> PortResult<()> {
        let Some(name) = base_file(&layout.revision.hash_id) else { return Ok(()) };
        self.write(&name, &crate::oryx::mapping::layout_to_json(layout))
    }
}

fn history_dir(revision_id: &str) -> Option<String> {
    let safe: String = revision_id.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    (!safe.is_empty()).then(|| format!("history/{safe}"))
}

fn history_id_ok(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

#[derive(Serialize, Deserialize)]
struct HistoryDto {
    flashed_at: u64,
    title: String,
    layout: serde_json::Value,
}

impl FlashHistoryStore for JsonStore {
    fn add(&self, layout: &Layout, flashed_at: u64) -> PortResult<String> {
        let Some(dir) = history_dir(&layout.revision.hash_id) else { return Ok(String::new()) };
        let mut id = format!("{flashed_at:012}");
        let mut n = 1;
        while self.dir.join(&dir).join(format!("{id}.json")).exists() {
            id = format!("{flashed_at:012}-{n}");
            n += 1;
        }
        let dto = HistoryDto {
            flashed_at,
            title: layout.title.clone(),
            layout: crate::oryx::mapping::layout_to_json(layout),
        };
        self.write(&format!("{dir}/{id}.json"), &dto)?;
        Ok(id)
    }

    fn list(&self, revision_id: &str) -> Vec<FlashedVersion> {
        let Some(dir) = history_dir(revision_id) else { return Vec::new() };
        let Ok(entries) = fs::read_dir(self.dir.join(&dir)) else { return Vec::new() };
        let mut out: Vec<FlashedVersion> = entries
            .flatten()
            .filter_map(|e| {
                let path = e.path();
                if path.extension()? != "json" {
                    return None;
                }
                let id = path.file_stem()?.to_str()?.to_string();
                let dto: HistoryDto = self.read(&format!("{dir}/{id}.json"))?;
                let layer_count = dto.layout.pointer("/revision/layers").and_then(|l| l.as_array()).map(Vec::len);
                let layer_count = match layer_count {
                    Some(n) => n,
                    None => crate::oryx::mapping::layout_from_json(&dto.layout).ok()?.revision.layers.len(),
                };
                Some(FlashedVersion { id, flashed_at: dto.flashed_at, title: dto.title, layer_count })
            })
            .collect();
        out.sort_by(|a, b| (b.flashed_at, &b.id).cmp(&(a.flashed_at, &a.id)));
        out
    }

    fn load(&self, revision_id: &str, id: &str) -> Option<Layout> {
        if !history_id_ok(id) {
            return None;
        }
        let dto: HistoryDto = self.read(&format!("{}/{id}.json", history_dir(revision_id)?))?;
        crate::oryx::mapping::layout_from_json(&dto.layout).ok()
    }

    fn remove(&self, revision_id: &str, id: &str) -> PortResult<()> {
        match (history_dir(revision_id), history_id_ok(id)) {
            (Some(dir), true) => self.remove(&format!("{dir}/{id}.json")),
            _ => Ok(()),
        }
    }
}

/// The system clock.
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_unix(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    }

    fn now_millis(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }
}

/// Writes exported files where the person chose.
#[derive(Default)]
pub struct LocalFiles;

impl FileWriter for LocalFiles {
    fn write_text(&self, path: &Path, text: &str) -> PortResult<()> {
        fs::write(path, text).map_err(|e| PortError::new(format!("{}: {e}", path.display())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let dir = std::env::temp_dir().join(format!("km-store-{}", std::process::id()));
        let store = JsonStore::new(&dir);
        let s = Settings { api_port: 6000, ..Settings::default() };
        SettingsStore::save(&store, &s).unwrap();
        assert_eq!(SettingsStore::load(&store).api_port, 6000);
        let s = Settings { reduce_motion: true, solid_glass: true, overlay_enabled: true, ..Settings::default() };
        SettingsStore::save(&store, &s).unwrap();
        assert_eq!(SettingsStore::load(&store), s);

        let mut h = Heatmap::new("rev1", 2, 3);
        h.keys[1][2] = 9;
        HeatmapStore::save(&store, &h).unwrap();
        assert_eq!(HeatmapStore::load(&store, "rev1").unwrap().count(1, 2), 9);

        let mut h = Heatmap::new("rev3", 2, 3);
        h.enabled = true;
        h.add_stroke(0, 1, 0);
        h.add_stroke(1, 2, 300);
        HeatmapStore::save(&store, &h).unwrap();
        let back = HeatmapStore::load(&store, "rev3").unwrap();
        assert_eq!(back.pair_count((0, 1), (1, 2)), 1);
        assert_eq!(back.pairs_total(), 1);
        // Old file without pairs.
        std::fs::write(
            dir.join("heatmaps/rev4.json"),
            r#"{"revision_id":"rev4","enabled":true,"keys":[[1,2]]}"#,
        )
        .unwrap();
        let old = HeatmapStore::load(&store, "rev4").unwrap();
        assert_eq!(old.count(0, 1), 2);
        assert_eq!(old.pairs_total(), 0);

        let b = vec![SmartLayerBinding { id: 1, app: "firefox".into(), layer: 2 }];
        SmartLayerStore::save(&store, "lay", &b).unwrap();
        assert_eq!(SmartLayerStore::load(&store, "lay"), b);
        HeatmapStore::clear(&store).unwrap();
        assert!(HeatmapStore::load(&store, "rev1").is_none());

        let mut l = crate::demo::demo_layout();
        l.title = "Prima".into();
        let rev = l.revision.hash_id.clone();
        let first = FlashHistoryStore::add(&store, &l, 100).unwrap();
        l.title = "Seconda".into();
        let second = FlashHistoryStore::add(&store, &l, 200).unwrap();
        let list = FlashHistoryStore::list(&store, &rev);
        assert_eq!(list.iter().map(|v| v.title.as_str()).collect::<Vec<_>>(), ["Seconda", "Prima"]);
        assert_eq!(list[0].layer_count, l.revision.layers.len());
        assert_eq!(FlashHistoryStore::load(&store, &rev, &first).unwrap().title, "Prima");
        FlashHistoryStore::remove(&store, &rev, &second).unwrap();
        assert_eq!(FlashHistoryStore::list(&store, &rev).len(), 1);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn old_settings_without_new_fields_still_load() {
        let dir = std::env::temp_dir().join(format!("km-store-old-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("settings.json"), r#"{"api_port": 7000, "theme": "dark"}"#).unwrap();
        let s = SettingsStore::load(&JsonStore::new(&dir));
        assert_eq!(s.api_port, 7000);
        assert_eq!(s.theme, ThemePreference::Dark);
        assert_eq!(s.language, LanguagePreference::System);
        assert!(!s.reduce_motion && !s.solid_glass);
        assert_eq!(s.overlay_look, OverlayAppearance::default());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn overlay_look_is_saved_and_clamped_on_load() {
        let dir = std::env::temp_dir().join(format!("km-store-look-{}", std::process::id()));
        let store = JsonStore::new(&dir);
        let look = OverlayAppearance { position: OverlayPosition::TopRight, width_percent: 45, opacity_percent: 60 };
        SettingsStore::save(&store, &Settings { overlay_look: look, ..Settings::default() }).unwrap();
        assert_eq!(SettingsStore::load(&store).overlay_look, look);
        std::fs::write(dir.join("settings.json"), r#"{"overlay_position": "moon", "overlay_width_percent": 99, "overlay_opacity_percent": 3}"#).unwrap();
        let s = SettingsStore::load(&store);
        assert_eq!((s.overlay_look.position, s.overlay_look.width_percent, s.overlay_look.opacity_percent), (OverlayPosition::BottomCenter, 60, 40));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn corrupt_files_fall_back_to_defaults() {
        let dir = std::env::temp_dir().join(format!("km-store-bad-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("heatmaps")).unwrap();
        std::fs::create_dir_all(dir.join("drafts")).unwrap();
        std::fs::create_dir_all(dir.join("history/rev1")).unwrap();
        for f in ["settings.json", "account.json", "smart_layers.json", "heatmaps/rev1.json", "drafts/rev1.json", "history/rev1/1.json"] {
            std::fs::write(dir.join(f), "{\"keys\": [[1,2], 5], \"x\": ").unwrap();
        }
        std::fs::write(dir.join("heatmaps/rev2.json"), "[]").unwrap();
        std::fs::write(dir.join("drafts/rev2.json"), "[1,2,3]").unwrap();
        let store = JsonStore::new(&dir);
        assert_eq!(SettingsStore::load(&store), Settings::default());
        assert!(AccountStore::load(&store).is_none());
        assert!(SmartLayerStore::load(&store, "x").is_empty());
        assert!(HeatmapStore::load(&store, "rev1").is_none());
        assert!(HeatmapStore::load(&store, "rev2").is_none());
        assert!(LayoutDraftStore::load(&store, "rev1").is_none());
        assert!(LayoutDraftStore::load(&store, "rev2").is_none());
        assert!(FlashHistoryStore::list(&store, "rev1").is_empty());
        assert!(FlashHistoryStore::load(&store, "rev1", "1").is_none());
        std::fs::remove_dir_all(dir).ok();
    }
}
