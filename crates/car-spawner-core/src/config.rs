//! INI configuration shared by the injector and the in-game DLL.
//!
//! File: `CarSpawner.ini` next to `CarSpawner.dll`.
//!
//! ```ini
//! [Settings]
//! Language=auto        ; auto | ru | en
//! Renderer=auto        ; auto | dx12 | dx11 (used when launching the game)
//!
//! [Keys]
//! Menu=F7
//! QuickSpawn=F8
//!
//! [Last]
//! VehicleId=101
//!
//! [Injector]
//! GamePath=C:\...\LibertyCity.exe
//! LaunchArgs=-dx12
//!
//! [Runtime]
//! Renderer=dx12        ; written by the injector right before injection
//! ```

use crate::lang::normalize_language_setting;
use crate::vehicles::{default_vehicle, find_by_id};
use std::fs;
use std::io;
use std::path::Path;

pub const INI_FILE_NAME: &str = "CarSpawner.ini";
pub const DLL_LOG_FILE_NAME: &str = "CarSpawner.log";
pub const INJECTOR_LOG_FILE_NAME: &str = "CarSpawnerInjector.log";
pub const DLL_FILE_NAME: &str = "CarSpawner.dll";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// `auto`, `ru` or `en`.
    pub language: String,
    /// `auto`, `dx12` or `dx11` (the preferred renderer for launching the game).
    pub renderer: String,
    /// Runtime renderer written by the injector (`dx12`, `dx11` or empty).
    pub runtime_renderer: String,
    pub menu_key: String,
    pub quick_key: String,
    pub last_vehicle_id: u16,
    pub game_path: String,
    pub dll_path: String,
    pub launch_args: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: "auto".to_string(),
            renderer: "auto".to_string(),
            runtime_renderer: String::new(),
            menu_key: "F7".to_string(),
            quick_key: "F8".to_string(),
            last_vehicle_id: default_vehicle().id,
            game_path: String::new(),
            dll_path: String::new(),
            launch_args: "-dx12".to_string(),
        }
    }
}

#[derive(Clone, Debug)]
struct Entry {
    section: String,
    key: String,
    value: String,
}

fn read_text(path: &Path) -> String {
    let bytes = fs::read(path).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes);
    text.strip_prefix('\u{feff}').unwrap_or(&text).to_string()
}

fn parse_entries(text: &str) -> Vec<Entry> {
    let mut section = String::new();
    let mut entries = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().to_string();
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            entries.push(Entry {
                section: section.clone(),
                key: key.trim().to_string(),
                value: value.trim().to_string(),
            });
        }
    }
    entries
}

fn find_entry<'a>(entries: &'a [Entry], section: &str, key: &str) -> Option<&'a str> {
    entries
        .iter()
        .find(|e| e.section.eq_ignore_ascii_case(section) && e.key.eq_ignore_ascii_case(key))
        .map(|e| e.value.as_str())
}

/// Reads a single value from an INI file (case-insensitive section and key).
pub fn ini_get(path: &Path, section: &str, key: &str) -> Option<String> {
    let text = read_text(path);
    let entries = parse_entries(&text);
    find_entry(&entries, section, key).map(|s| s.to_string())
}

fn is_section_line(line: &str, section: &str) -> bool {
    let t = line.trim();
    t.starts_with('[') && t.ends_with(']') && t[1..t.len() - 1].trim().eq_ignore_ascii_case(section)
}

fn key_of_line(line: &str) -> Option<&str> {
    let t = line.trim();
    if t.starts_with(';') || t.starts_with('#') || t.starts_with('[') {
        return None;
    }
    t.split_once('=').map(|(k, _)| k.trim())
}

fn set_in_lines(lines: &mut Vec<String>, section: &str, key: &str, value: &str) {
    let new_line = format!("{key}={value}");
    let start = lines.iter().position(|l| is_section_line(l, section));
    let Some(start) = start else {
        if lines.last().map(|l| !l.trim().is_empty()).unwrap_or(false) {
            lines.push(String::new());
        }
        lines.push(format!("[{section}]"));
        lines.push(new_line);
        return;
    };

    let mut end = lines.len();
    for (i, line) in lines.iter().enumerate().skip(start + 1) {
        let t = line.trim();
        if t.starts_with('[') && t.ends_with(']') {
            end = i;
            break;
        }
    }
    if let Some(i) = (start + 1..end).find(|&i| {
        key_of_line(&lines[i])
            .map(|k| k.eq_ignore_ascii_case(key))
            .unwrap_or(false)
    }) {
        lines[i] = new_line;
        return;
    }

    // Insert after the last non-empty line of the section, before trailing blank lines.
    let mut insert_at = end;
    while insert_at > start + 1 && lines[insert_at - 1].trim().is_empty() {
        insert_at -= 1;
    }
    lines.insert(insert_at, new_line);
}

/// Updates one or more values in an INI file, preserving all unrelated lines, comments and ordering.
pub fn ini_set_many(path: &Path, updates: &[(&str, &str, &str)]) -> io::Result<()> {
    let text = read_text(path);
    let mut lines: Vec<String> = text
        .lines()
        .map(|l| l.trim_end_matches('\r').to_string())
        .collect();
    for (section, key, value) in updates {
        set_in_lines(&mut lines, section, key, value);
    }
    let mut out = lines.join("\r\n");
    out.push_str("\r\n");
    fs::write(path, out)
}

pub fn ini_set(path: &Path, section: &str, key: &str, value: &str) -> io::Result<()> {
    ini_set_many(path, &[(section, key, value)])
}

impl Config {
    pub fn load(path: &Path) -> Self {
        let text = read_text(path);
        let entries = parse_entries(&text);
        let get = |section: &str, key: &str| {
            find_entry(&entries, section, key)
                .unwrap_or("")
                .trim()
                .to_string()
        };
        let d = Config::default();

        let language = normalize_language_setting(&get("Settings", "Language")).to_string();
        let renderer_raw = get("Settings", "Renderer").to_ascii_lowercase();
        let renderer = match renderer_raw.as_str() {
            "dx11" | "d3d11" | "11" => "dx11",
            "dx12" | "d3d12" | "12" => "dx12",
            _ => "auto",
        }
        .to_string();
        let runtime_raw = get("Runtime", "Renderer").to_ascii_lowercase();
        let runtime_renderer = match runtime_raw.as_str() {
            "dx11" | "d3d11" | "11" => "dx11",
            "dx12" | "d3d12" | "12" => "dx12",
            _ => "",
        }
        .to_string();
        let menu_key = non_empty(get("Keys", "Menu"), &d.menu_key);
        let quick_key = non_empty(get("Keys", "QuickSpawn"), &d.quick_key);
        let last_raw = get("Last", "VehicleId");
        let last_vehicle_id = last_raw
            .parse::<u16>()
            .ok()
            .filter(|id| find_by_id(*id).is_some())
            .unwrap_or(d.last_vehicle_id);
        let game_path = get("Injector", "GamePath");
        let dll_path = get("Injector", "DllPath");
        let launch_args = non_empty(get("Injector", "LaunchArgs"), &d.launch_args);

        Self {
            language,
            renderer,
            runtime_renderer,
            menu_key,
            quick_key,
            last_vehicle_id,
            game_path,
            dll_path,
            launch_args,
        }
    }

    /// Writes any missing settings with their defaults so the INI is self-documenting after first launch.
    pub fn ensure_defaults(path: &Path) -> io::Result<()> {
        let d = Config::default();
        let last_id = d.last_vehicle_id.to_string();
        let updates: Vec<(&str, &str, &str)> = vec![
            ("Settings", "Language", d.language.as_str()),
            ("Settings", "Renderer", d.renderer.as_str()),
            ("Keys", "Menu", d.menu_key.as_str()),
            ("Keys", "QuickSpawn", d.quick_key.as_str()),
            ("Last", "VehicleId", last_id.as_str()),
            ("Injector", "GamePath", ""),
            ("Injector", "LaunchArgs", d.launch_args.as_str()),
        ];
        let text = read_text(path);
        let entries = parse_entries(&text);
        let missing: Vec<(&str, &str, &str)> = updates
            .into_iter()
            .filter(|(section, key, _)| find_entry(&entries, section, key).is_none())
            .collect();
        if missing.is_empty() {
            Ok(())
        } else {
            ini_set_many(path, &missing)
        }
    }
}

fn non_empty(value: String, fallback: &str) -> String {
    if value.is_empty() {
        fallback.to_string()
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT_ID: AtomicU32 = AtomicU32::new(1);

    fn temp_ini() -> std::path::PathBuf {
        let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
        std::env::temp_dir().join(format!(
            "car-spawner-core-test-{}-{id}.ini",
            std::process::id()
        ))
    }

    #[test]
    fn ini_roundtrip_preserves_comments_and_other_keys() {
        let path = temp_ini();
        fs::write(
            &path,
            "; top comment\r\n[Settings]\r\nLanguage=ru\r\n; keep me\r\nRenderer=dx11\r\n\r\n[Keys]\r\nMenu=F7\r\n",
        )
        .unwrap();

        ini_set_many(
            &path,
            &[
                ("Settings", "Language", "en"),
                ("Settings", "NewKey", "hello"),
                ("Keys", "QuickSpawn", "F9"),
                ("Last", "VehicleId", "122"),
            ],
        )
        .unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("; top comment"));
        assert!(text.contains("; keep me"));
        assert!(text.contains("Language=en"));
        assert!(text.contains("NewKey=hello"));
        assert!(text.contains("Renderer=dx11"));
        assert!(text.contains("[Last]\r\nVehicleId=122"));
        assert!(text.contains("QuickSpawn=F9"));

        fs::remove_file(&path).ok();
    }

    #[test]
    fn loads_config_with_defaults() {
        let path = temp_ini();
        fs::remove_file(&path).ok();
        let cfg = Config::load(&path);
        assert_eq!(cfg.language, "auto");
        assert_eq!(cfg.menu_key, "F7");
        assert_eq!(cfg.quick_key, "F8");
        assert_eq!(cfg.last_vehicle_id, 101);
        assert_eq!(cfg.launch_args, "-dx12");

        Config::ensure_defaults(&path).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("[Settings]"));
        assert!(text.contains("Language=auto"));
        assert!(text.contains("Renderer=auto"));
        assert!(text.contains("VehicleId=101"));
        fs::remove_file(&path).ok();
    }

    #[test]
    fn sanitises_invalid_values() {
        let path = temp_ini();
        fs::write(
            &path,
            "[Settings]\nLanguage=Klingon\nRenderer=DirectX 99\n[Last]\nVehicleId=9999\n[Keys]\nMenu=\n",
        )
        .unwrap();
        let cfg = Config::load(&path);
        assert_eq!(cfg.language, "auto");
        assert_eq!(cfg.renderer, "auto");
        assert_eq!(cfg.last_vehicle_id, 101);
        assert_eq!(cfg.menu_key, "F7");
        fs::remove_file(&path).ok();
    }
}
