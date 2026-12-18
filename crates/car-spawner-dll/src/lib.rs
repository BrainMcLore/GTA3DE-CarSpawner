//! GTA III: The Definitive Edition (1.112.48699928) — Car Spawner DLL.
//!
//! Injected directly into `LibertyCity.exe` by `CarSpawnerInjector.exe` (or any x64 injector).
//! Rendering is done with `hudhook` + Dear ImGui over DirectX 12 or DirectX 11; game actions run
//! on the game thread through a detour on `CTimer::Update`.
//!
//! The RVAs below were reverse-engineered from `LibertyCity.exe` 1.0.112.48699928 and are verified
//! byte-for-byte at startup. Any other game build is rejected with a message instead of crashing.

#![allow(non_snake_case)]

mod game;
mod logging;
mod overlay;

use car_spawner_core::config::{Config, DLL_LOG_FILE_NAME, INI_FILE_NAME};
use car_spawner_core::keys::{key_name, parse_key_name};
use car_spawner_core::lang::Language;
use car_spawner_core::strings::dll_strings;
use car_spawner_core::vehicles::find_by_id;
use hudhook::hooks::dx11::ImguiDx11Hooks;
use hudhook::hooks::dx12::ImguiDx12Hooks;
use hudhook::windows::Win32::Foundation::{HINSTANCE, HMODULE};
use hudhook::windows::Win32::Globalization::GetUserDefaultUILanguage;
use hudhook::windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use hudhook::windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use hudhook::windows::Win32::System::Threading::{
    CreateThread, GetCurrentProcessId, THREAD_CREATION_FLAGS,
};
use hudhook::windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, MessageBoxW, MB_ICONERROR, MB_OK,
    MB_SETFOREGROUND, MB_TOPMOST,
};
use hudhook::Hudhook;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU16, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------
// Global state shared between the render thread, the game thread and the UI
// ---------------------------------------------------------------------------

pub static DLL_DIR: OnceLock<PathBuf> = OnceLock::new();
pub static CONFIG_PATH: OnceLock<PathBuf> = OnceLock::new();
pub static GAME_BASE: AtomicUsize = AtomicUsize::new(0);
pub static OPEN_KEY: AtomicU16 = AtomicU16::new(0x76); // F7
pub static QUICK_KEY: AtomicU16 = AtomicU16::new(0x77); // F8
pub static LANGUAGE: AtomicU8 = AtomicU8::new(0);
pub static LAST_VEHICLE_ID: AtomicU16 = AtomicU16::new(101);
pub static SPAWN_QUEUE: Mutex<VecDeque<u16>> = Mutex::new(VecDeque::new());
pub static NOTES: Mutex<Vec<Note>> = Mutex::new(Vec::new());

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteKind {
    Info,
    Success,
    Error,
}

#[derive(Clone, Debug)]
pub struct Note {
    pub text: String,
    pub kind: NoteKind,
    pub created: Instant,
    pub expires: Instant,
}

pub fn language() -> Language {
    Language::from_index(LANGUAGE.load(Ordering::Relaxed))
}

pub fn config_path() -> Option<&'static Path> {
    CONFIG_PATH.get().map(|p| p.as_path())
}

/// Shows a toast for 3.5 seconds. Safe to call from either thread.
pub fn notify(text: impl Into<String>, kind: NoteKind) {
    notify_for(text, kind, Duration::from_millis(3500));
}

/// Shows a toast for a custom duration (used for the startup hint, which may wait for the overlay).
pub fn notify_for(text: impl Into<String>, kind: NoteKind, ttl: Duration) {
    let now = Instant::now();
    let mut notes = NOTES.lock().unwrap_or_else(|e| e.into_inner());
    let text = text.into();
    if let Some(existing) = notes.iter_mut().find(|n| n.text == text) {
        existing.created = now;
        existing.expires = now + ttl;
        existing.kind = kind;
        return;
    }
    notes.push(Note {
        text,
        kind,
        created: now,
        expires: now + ttl,
    });
    if notes.len() > 5 {
        let overflow = notes.len() - 5;
        notes.drain(..overflow);
    }
}

/// True when the foreground window belongs to this game process.
pub fn game_window_foreground() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        pid == GetCurrentProcessId()
    }
}

// ---------------------------------------------------------------------------
// Renderer selection
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Renderer {
    Dx11,
    Dx12,
}

impl Renderer {
    fn from_token(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "dx11" | "d3d11" | "11" => Some(Renderer::Dx11),
            "dx12" | "d3d12" | "12" => Some(Renderer::Dx12),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Renderer::Dx11 => "DX11",
            Renderer::Dx12 => "DX12",
        }
    }
}

/// Resolves which graphics API hook to install.
///
/// Priority:
/// 1. `[Runtime] Renderer` written by the injector right before injection;
/// 2. `CARSPAWNER_RENDERER` environment variable (passed by the injector when launching);
/// 3. explicit `[Settings] Renderer` (`dx11`/`dx12`);
/// 4. `-dx11` / `-dx12` on the game command line;
/// 5. DirectX 12 (the default used by the injector).
fn resolve_renderer(config: &Config) -> Renderer {
    if let Some(r) = Renderer::from_token(&config.runtime_renderer) {
        return r;
    }
    if let Ok(v) = std::env::var("CARSPAWNER_RENDERER") {
        if let Some(r) = Renderer::from_token(&v) {
            return r;
        }
    }
    if let Some(r) = Renderer::from_token(&config.renderer) {
        return r;
    }
    let mut chosen = None;
    for arg in std::env::args().skip(1) {
        let lower = arg.to_ascii_lowercase();
        if lower == "-dx11" || lower == "-d3d11" {
            chosen = Some(Renderer::Dx11);
        } else if lower == "-dx12" || lower == "-d3d12" {
            chosen = Some(Renderer::Dx12);
        }
    }
    chosen.unwrap_or(Renderer::Dx12)
}

// ---------------------------------------------------------------------------
// Startup
// ---------------------------------------------------------------------------

fn module_path(hmodule: HINSTANCE) -> Option<PathBuf> {
    let mut buf = vec![0u16; 32768];
    let len = unsafe { GetModuleFileNameW(Some(HMODULE(hmodule.0)), &mut buf) } as usize;
    if len == 0 || len >= buf.len() {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(&buf[..len])))
}

fn on_attached_thread(hmodule: HINSTANCE) {
    let Some(dll_path) = module_path(hmodule) else {
        return;
    };
    let dir = dll_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    let _ = DLL_DIR.set(dir.clone());
    let config_path = dir.join(INI_FILE_NAME);
    let _ = CONFIG_PATH.set(config_path.clone());
    logging::init(&dir.join(DLL_LOG_FILE_NAME));

    logline!(
        "Car Spawner {} (Rust) starting; DLL: {}",
        car_spawner_core::version_string(),
        dll_path.display()
    );

    // Config and language are needed even for the unsupported-build message.
    let mut config = Config::load(&config_path);
    let _ = Config::ensure_defaults(&config_path);
    let system_lang = unsafe { GetUserDefaultUILanguage() };
    let lang = Language::from_setting(&config.language, system_lang);
    LANGUAGE.store(lang.index(), Ordering::Relaxed);
    let strings = dll_strings(lang);

    // Verify the game build before touching anything in the executable.
    let base = unsafe { hudhook::windows::Win32::System::LibraryLoader::GetModuleHandleW(None) }
        .map(|m| m.0 as usize)
        .unwrap_or(0);
    GAME_BASE.store(base, Ordering::SeqCst);
    if !game::verify_build() {
        logline!("Unsupported LibertyCity.exe; Car Spawner is disabled.");
        let text: Vec<u16> = strings
            .unsupported
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let caption: Vec<u16> = "Car Spawner\0".encode_utf16().collect();
        unsafe {
            MessageBoxW(
                None,
                hudhook::windows::core::PCWSTR::from_raw(text.as_ptr()),
                hudhook::windows::core::PCWSTR::from_raw(caption.as_ptr()),
                MB_OK | MB_ICONERROR | MB_SETFOREGROUND | MB_TOPMOST,
            );
        }
        return;
    }

    // Keys and persisted selection.
    let mut open_key = parse_key_name(&config.menu_key, 0x76);
    if open_key == 0 {
        open_key = 0x76;
    }
    let mut quick_key = parse_key_name(&config.quick_key, 0x77);
    if quick_key != 0 && quick_key == open_key {
        quick_key = if open_key != 0x77 { 0x77 } else { 0 };
        logline!(
            "QuickSpawn key matched the menu key; adjusted to {}.",
            key_name(quick_key)
        );
    }
    config.menu_key = key_name(open_key);
    config.quick_key = key_name(quick_key);
    OPEN_KEY.store(open_key, Ordering::Relaxed);
    QUICK_KEY.store(quick_key, Ordering::Relaxed);
    let last_id = if find_by_id(config.last_vehicle_id).is_some() {
        config.last_vehicle_id
    } else {
        101
    };
    LAST_VEHICLE_ID.store(last_id, Ordering::Relaxed);
    logline!(
        "Language: {}; menu key: {}; quick key: {}; last vehicle ID: {}.",
        lang.code(),
        key_name(open_key),
        key_name(quick_key),
        last_id
    );

    // Game-thread hook for spawning and the F8 hotkey.
    if let Err(e) = game::install_hooks() {
        logline!("Couldn't hook CTimer::Update: {e}. Spawning will not work.");
    }

    // Renderer: only one API hook set can be registered per process (hudhook shares Present targets).
    let renderer = resolve_renderer(&config);
    logline!("Installing {} overlay hooks...", renderer.as_str());
    let builder = Hudhook::builder();
    let apply = match renderer {
        Renderer::Dx12 => builder
            .with::<ImguiDx12Hooks>(overlay::Overlay::new())
            .with_hmodule(hmodule)
            .build()
            .apply(),
        Renderer::Dx11 => builder
            .with::<ImguiDx11Hooks>(overlay::Overlay::new())
            .with_hmodule(hmodule)
            .build()
            .apply(),
    };
    match apply {
        Ok(()) => logline!("HUD hooks installed ({}).", renderer.as_str()),
        Err(e) => {
            logline!("Couldn't apply HUD hooks: {e:?}.");
            return;
        }
    }

    // The overlay may only appear after the game finishes loading; keep the hint visible for 20 seconds.
    let menu_name = key_name(open_key);
    let quick_name = if quick_key == 0 {
        "—".to_string()
    } else {
        key_name(quick_key)
    };
    let hint = strings
        .startup_hint
        .replace("{menu}", &menu_name)
        .replace("{quick}", &quick_name);
    notify_for(hint, NoteKind::Info, Duration::from_secs(20));
    logline!(
        "Ready: {}, {} vehicles.",
        renderer.as_str(),
        car_spawner_core::vehicles::VEHICLES.len()
    );
}

unsafe extern "system" fn start_thread(param: *mut c_void) -> u32 {
    on_attached_thread(HINSTANCE(param));
    0
}

/// Standard DLL entry point. Spawns a worker thread so no game code runs under the loader lock.
///
/// # Safety
/// Called by the Windows loader with a valid module handle on `DLL_PROCESS_ATTACH`.
#[no_mangle]
pub unsafe extern "system" fn DllMain(
    hmodule: HINSTANCE,
    reason: u32,
    _reserved: *mut c_void,
) -> i32 {
    if reason == DLL_PROCESS_ATTACH {
        let mut thread_id = 0u32;
        let _ = CreateThread(
            None,
            0,
            Some(start_thread),
            Some(hmodule.0),
            THREAD_CREATION_FLAGS(0),
            Some(&mut thread_id),
        );
    }
    1
}
