//! Platform layer of the injector: logging, game discovery, process handling and DLL injection.
//! Everything here is implemented with the Win32 API through the `windows` crate.

use car_spawner_core::config::{
    ini_set, Config, DLL_FILE_NAME, INI_FILE_NAME, INJECTOR_LOG_FILE_NAME,
};
use car_spawner_core::lang::Language;
use car_spawner_core::strings::injector_strings;
use std::collections::HashSet;
use std::ffi::c_void;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::{BOOL, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_SUCCESS, HANDLE, HWND, LPARAM, WAIT_OBJECT_0,
};
use windows::Win32::System::Diagnostics::Debug::WriteProcessMemory;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Module32FirstW, Module32NextW, Process32FirstW, Process32NextW,
    MODULEENTRY32W, PROCESSENTRY32W, TH32CS_SNAPMODULE, TH32CS_SNAPMODULE32, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Memory::{
    VirtualAllocEx, VirtualFreeEx, MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
    KEY_READ, REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE,
};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{
    CreateRemoteThread, GetExitCodeProcess, GetExitCodeThread, IsWow64Process, OpenProcess,
    WaitForSingleObject, LPTHREAD_START_ROUTINE, PROCESS_CREATE_THREAD, PROCESS_QUERY_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_VM_OPERATION, PROCESS_VM_READ,
    PROCESS_VM_WRITE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindow, GetWindowLongPtrW, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetForegroundWindow, ShowWindow,
    GWL_STYLE, GW_OWNER, SW_RESTORE, WS_CAPTION,
};

const GAME_PROCESS: &str = "LibertyCity.exe";
const GAME_EXE: &str = "LibertyCity.exe";
const TARGET_MODULE: &str = "CarSpawner.dll";
const STILL_ACTIVE_CODE: u32 = 259;

pub fn tick_ms() -> u64 {
    unsafe { GetTickCount64() }
}

// ---------------------------------------------------------------------------
// Logging
// ---------------------------------------------------------------------------

static LOGGER: OnceLock<Mutex<File>> = OnceLock::new();

pub fn init_logger(path: &Path) {
    let open = |p: &Path| {
        OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(p)
    };
    let file = open(path).or_else(|_| open(&std::env::temp_dir().join(INJECTOR_LOG_FILE_NAME)));
    if let Ok(mut f) = file {
        let _ = f.write_all(&[0xEF, 0xBB, 0xBF]); // UTF-8 BOM so Notepad shows Cyrillic correctly
        let _ = LOGGER.set(Mutex::new(f));
    }
}

pub fn log_line(message: &str) {
    let Some(logger) = LOGGER.get() else {
        return;
    };
    if let Ok(mut file) = logger.lock() {
        let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let _ = writeln!(
            file,
            "[{:02}:{:02}:{:02}] {}",
            now.wHour, now.wMinute, now.wSecond, message
        );
        let _ = file.flush();
    }
}

// ---------------------------------------------------------------------------
// Paths and helpers
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Paths {
    pub exe_dir: PathBuf,
    pub ini: PathBuf,
    pub log: PathBuf,
    pub default_dll: PathBuf,
}

impl Paths {
    pub fn new() -> Self {
        let exe =
            std::env::current_exe().unwrap_or_else(|_| PathBuf::from("CarSpawnerInjector.exe"));
        let exe_dir = exe
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            ini: exe_dir.join(INI_FILE_NAME),
            log: exe_dir.join(INJECTOR_LOG_FILE_NAME),
            default_dll: exe_dir.join(DLL_FILE_NAME),
            exe_dir,
        }
    }
}

pub fn trim_path(input: &str) -> String {
    let mut s = input.trim();
    loop {
        let unquoted = s
            .strip_prefix('"')
            .and_then(|x| x.strip_suffix('"'))
            .or_else(|| s.strip_prefix('\'').and_then(|x| x.strip_suffix('\'')));
        match unquoted {
            Some(inner) => s = inner.trim(),
            None => break,
        }
    }
    s.to_string()
}

pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wide_buf_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

pub fn resolve_dll_path(paths: &Paths, config: &Config) -> PathBuf {
    if !config.dll_path.trim().is_empty() {
        let configured = PathBuf::from(trim_path(&config.dll_path));
        let full = if configured.is_absolute() {
            configured
        } else {
            paths.exe_dir.join(configured)
        };
        if full.is_file() {
            return full;
        }
    }
    paths.default_dll.clone()
}

// ---------------------------------------------------------------------------
// Registry and game discovery
// ---------------------------------------------------------------------------

fn reg_get_string(root: HKEY, subkey: &str, value: Option<&str>) -> Option<String> {
    let subkey_w = to_wide(subkey);
    let mut hkey = HKEY::default();
    let rc = unsafe {
        RegOpenKeyExW(
            root,
            PCWSTR::from_raw(subkey_w.as_ptr()),
            None,
            KEY_READ,
            &mut hkey,
        )
    };
    if rc != ERROR_SUCCESS {
        return None;
    }
    let value_w = value.map(to_wide);
    let value_ptr = value_w
        .as_ref()
        .map(|v| PCWSTR::from_raw(v.as_ptr()))
        .unwrap_or(PCWSTR::null());
    let mut kind = REG_VALUE_TYPE::default();
    let mut bytes = 0u32;
    let rc = unsafe {
        RegQueryValueExW(
            hkey,
            value_ptr,
            None,
            Some(&mut kind),
            None,
            Some(&mut bytes),
        )
    };
    let mut result = None;
    if rc == ERROR_SUCCESS && (kind == REG_SZ || kind == REG_EXPAND_SZ) && bytes > 0 {
        let mut buf = vec![0u16; bytes as usize / 2 + 2];
        let mut got = bytes;
        let rc = unsafe {
            RegQueryValueExW(
                hkey,
                value_ptr,
                None,
                Some(&mut kind),
                Some(buf.as_mut_ptr() as *mut u8),
                Some(&mut got),
            )
        };
        if rc == ERROR_SUCCESS {
            let s = wide_buf_to_string(&buf);
            let s = s.trim().to_string();
            if !s.is_empty() {
                result = Some(s);
            }
        }
    }
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    result
}

fn find_game_exe_in_tree(root: &Path) -> Option<PathBuf> {
    if root.as_os_str().is_empty() {
        return None;
    }
    if root.is_file()
        && root
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.eq_ignore_ascii_case(GAME_EXE))
            .unwrap_or(false)
    {
        return Some(root.to_path_buf());
    }
    const RELS: [&str; 5] = [
        "LibertyCity.exe",
        "Gameface\\Binaries\\Win64\\LibertyCity.exe",
        "GTA III - The Definitive Edition\\Gameface\\Binaries\\Win64\\LibertyCity.exe",
        "GTA III - Definitive Edition\\Gameface\\Binaries\\Win64\\LibertyCity.exe",
        "Grand Theft Auto III - The Definitive Edition\\Gameface\\Binaries\\Win64\\LibertyCity.exe",
    ];
    for rel in RELS {
        let candidate = root.join(rel);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Parses the quoted tokens on one VDF/ACF line: `"key" "value"` -> `(key, value)`.
fn vdf_pair(line: &str) -> Option<(String, String)> {
    let mut tokens: Vec<String> = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c == '"' {
            chars.next();
            let mut token = String::new();
            while let Some(ch) = chars.next() {
                match ch {
                    '\\' => {
                        if let Some(&next) = chars.peek() {
                            if next == '\\' || next == '"' {
                                token.push(next);
                                chars.next();
                                continue;
                            }
                        }
                        token.push('\\');
                    }
                    '"' => break,
                    _ => token.push(ch),
                }
            }
            tokens.push(token);
            if tokens.len() == 2 {
                break;
            }
        } else {
            chars.next();
        }
    }
    if tokens.len() >= 2 {
        Some((tokens[0].clone(), tokens[1].clone()))
    } else {
        None
    }
}

fn read_text_lossy(path: &Path) -> String {
    fs::read(path)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default()
}

fn steam_libraries(steam_root: &str) -> Vec<String> {
    let mut libs = Vec::new();
    let mut seen = HashSet::new();
    let add = |lib: String, libs: &mut Vec<String>, seen: &mut HashSet<String>| {
        let normalized = lib.trim().replace('/', "\\");
        if !normalized.is_empty() && seen.insert(normalized.to_ascii_lowercase()) {
            libs.push(normalized);
        }
    };
    add(steam_root.to_string(), &mut libs, &mut seen);
    let vdf = read_text_lossy(
        &Path::new(steam_root)
            .join("steamapps")
            .join("libraryfolders.vdf"),
    );
    for line in vdf.lines() {
        if let Some((key, value)) = vdf_pair(line) {
            if key.eq_ignore_ascii_case("path") {
                add(value, &mut libs, &mut seen);
            }
        }
    }
    libs
}

/// Auto-detects `LibertyCity.exe` in registry, Steam libraries, common folders and next to the injector.
pub fn detect_game_path(paths: &Paths) -> Option<PathBuf> {
    // 1. App Paths registration.
    let app_path_key = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\LibertyCity.exe";
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        if let Some(p) = reg_get_string(root, app_path_key, None) {
            let path = PathBuf::from(trim_path(&p));
            if path.is_file() {
                return Some(path);
            }
        }
    }

    // 2. Next to or above the injector.
    let mut dir = paths.exe_dir.clone();
    for _ in 0..4 {
        if let Some(found) = find_game_exe_in_tree(&dir) {
            return Some(found);
        }
        match dir.parent() {
            Some(parent) if parent != dir => dir = parent.to_path_buf(),
            _ => break,
        }
    }

    // 3. Steam libraries.
    let steam_path = reg_get_string(
        HKEY_CURRENT_USER,
        "Software\\Valve\\Steam",
        Some("SteamPath"),
    )
    .or_else(|| {
        reg_get_string(
            HKEY_LOCAL_MACHINE,
            "SOFTWARE\\WOW6432Node\\Valve\\Steam",
            Some("InstallPath"),
        )
    })
    .or_else(|| {
        reg_get_string(
            HKEY_LOCAL_MACHINE,
            "SOFTWARE\\Valve\\Steam",
            Some("InstallPath"),
        )
    });
    if let Some(steam_path) = steam_path {
        for lib in steam_libraries(&steam_path) {
            let steamapps = Path::new(&lib).join("steamapps");
            for app_id in ["1546970", "1546971", "1546972"] {
                let acf = read_text_lossy(&steamapps.join(format!("appmanifest_{app_id}.acf")));
                if let Some((_, install_dir)) = acf.lines().find_map(|line| {
                    vdf_pair(line).filter(|(k, _)| k.eq_ignore_ascii_case("installdir"))
                }) {
                    if let Some(found) =
                        find_game_exe_in_tree(&steamapps.join("common").join(install_dir.trim()))
                    {
                        return Some(found);
                    }
                }
            }
            let common = steamapps.join("common");
            for name in [
                "Grand Theft Auto III - The Definitive Edition",
                "GTA III - The Definitive Edition",
                "GTA - The Trilogy - The Definitive Edition",
                "GTA - The Trilogy - DE",
                "Grand Theft Auto The Trilogy - The Definitive Edition",
            ] {
                if let Some(found) = find_game_exe_in_tree(&common.join(name)) {
                    return Some(found);
                }
            }
        }
    }

    // 4. Common install folders (repacks, Rockstar, Epic, portable installs).
    let mut roots: Vec<PathBuf> = Vec::new();
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Ok(value) = std::env::var(var) {
            if !value.is_empty() {
                roots.push(PathBuf::from(value));
            }
        }
    }
    for drive in ["C:", "D:", "E:", "F:", "G:"] {
        let games = PathBuf::from(format!("{drive}\\Games"));
        roots.push(games.join("GTA - The Trilogy - DE"));
        roots.push(games.join("GTA - The Trilogy - The Definitive Edition"));
        roots.push(games.join("GTA - The Trilogy - Definitive Edition"));
        roots.push(games.join("GTA III - The Definitive Edition"));
        roots.push(games.join("GTA III - Definitive Edition"));
        roots.push(games.join("Grand Theft Auto III - The Definitive Edition"));
        roots.push(games);
    }
    for root in roots {
        if let Some(found) = find_game_exe_in_tree(&root) {
            return Some(found);
        }
        for sub in [
            "Rockstar Games\\GTA III - The Definitive Edition",
            "Epic Games\\GTAIIITheDefinitiveEdition",
            "Epic Games\\GTA III - The Definitive Edition",
            "Steam\\steamapps\\common\\Grand Theft Auto III - The Definitive Edition",
            "Steam\\steamapps\\common\\GTA - The Trilogy - DE",
        ] {
            if let Some(found) = find_game_exe_in_tree(&root.join(sub)) {
                return Some(found);
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Processes, windows and modules
// ---------------------------------------------------------------------------

struct WindowSearch {
    pid: u32,
    best: Option<HWND>,
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut WindowSearch);
    let mut wpid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut wpid));
    if wpid != ctx.pid || !IsWindowVisible(hwnd).as_bool() {
        return BOOL(1);
    }
    if let Ok(owner) = GetWindow(hwnd, GW_OWNER) {
        if !owner.0.is_null() {
            return BOOL(1);
        }
    }
    let mut class_buf = [0u16; 64];
    let class_len = GetClassNameW(hwnd, &mut class_buf).max(0) as usize;
    let class_name = String::from_utf16_lossy(&class_buf[..class_len.min(class_buf.len())]);
    let mut title_buf = [0u16; 256];
    let title_len = GetWindowTextW(hwnd, &mut title_buf).max(0) as usize;
    let has_caption = (GetWindowLongPtrW(hwnd, GWL_STYLE) & (WS_CAPTION.0 as isize)) != 0;
    if class_name.eq_ignore_ascii_case("UnrealWindow") || title_len > 0 || has_caption {
        ctx.best = Some(hwnd);
        return BOOL(0);
    }
    BOOL(1)
}

pub fn find_main_window(pid: u32) -> Option<HWND> {
    let mut ctx = WindowSearch { pid, best: None };
    unsafe {
        let _ = EnumWindows(Some(enum_windows_proc), LPARAM(&mut ctx as *mut _ as isize));
    }
    ctx.best
}

fn file_toolhelp_processes() -> Vec<(u32, String)> {
    let mut result = Vec::new();
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return result;
    };
    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut ok = unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok();
    while ok {
        result.push((entry.th32ProcessID, wide_buf_to_string(&entry.szExeFile)));
        ok = unsafe { Process32NextW(snapshot, &mut entry) }.is_ok();
    }
    unsafe {
        let _ = CloseHandle(snapshot);
    }
    result
}

/// Returns `(pid, Some(hwnd))` for a running `LibertyCity.exe`; prefers a process that has a window.
pub fn find_game_process() -> Option<(u32, Option<HWND>)> {
    let mut first_pid = None;
    for (pid, name) in file_toolhelp_processes() {
        if !name.eq_ignore_ascii_case(GAME_PROCESS) {
            continue;
        }
        if let Some(hwnd) = find_main_window(pid) {
            return Some((pid, Some(hwnd)));
        }
        if first_pid.is_none() {
            first_pid = Some(pid);
        }
    }
    first_pid.map(|pid| (pid, None))
}

pub fn process_alive(pid: u32) -> bool {
    let Ok(handle) = (unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            false,
            pid,
        )
    }) else {
        return false;
    };
    let mut code = 0u32;
    let alive =
        unsafe { GetExitCodeProcess(handle, &mut code) }.is_ok() && code == STILL_ACTIVE_CODE;
    unsafe {
        let _ = CloseHandle(handle);
    }
    alive
}

fn module_names(pid: u32) -> Vec<String> {
    let mut names = Vec::new();
    let Ok(snapshot) =
        (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid) })
    else {
        return names;
    };
    let mut entry = MODULEENTRY32W {
        dwSize: std::mem::size_of::<MODULEENTRY32W>() as u32,
        ..Default::default()
    };
    let mut ok = unsafe { Module32FirstW(snapshot, &mut entry) }.is_ok();
    while ok {
        names.push(wide_buf_to_string(&entry.szModule));
        ok = unsafe { Module32NextW(snapshot, &mut entry) }.is_ok();
    }
    unsafe {
        let _ = CloseHandle(snapshot);
    }
    names
}

fn is_module_loaded(pid: u32, module: &str) -> bool {
    module_names(pid)
        .iter()
        .any(|n| n.eq_ignore_ascii_case(module))
}

/// Detects whether a running game uses DirectX 12 or DirectX 11 from its loaded modules.
pub fn detect_renderer(pid: u32) -> Option<&'static str> {
    let names = module_names(pid);
    let has_dx12 = names.iter().any(|n| n.eq_ignore_ascii_case("d3d12.dll"));
    let has_dx11 = names.iter().any(|n| n.eq_ignore_ascii_case("d3d11.dll"));
    if has_dx12 {
        Some("dx12")
    } else if has_dx11 {
        Some("dx11")
    } else {
        None
    }
}

fn wait_renderer(pid: u32, timeout: Duration) -> Option<&'static str> {
    let start = Instant::now();
    loop {
        if let Some(r) = detect_renderer(pid) {
            return Some(r);
        }
        if start.elapsed() >= timeout {
            return None;
        }
        std::thread::sleep(Duration::from_millis(120));
    }
}

pub fn bring_game_to_foreground() {
    if let Some((_, Some(hwnd))) = find_game_process() {
        unsafe {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

// ---------------------------------------------------------------------------
// Rendering API choice and launch
// ---------------------------------------------------------------------------

fn explicit_renderer(value: &str) -> Option<&'static str> {
    match value.trim().to_ascii_lowercase().as_str() {
        "dx11" | "d3d11" | "11" => Some("dx11"),
        "dx12" | "d3d12" | "12" => Some("dx12"),
        _ => None,
    }
}

/// Last `-dx11` / `-dx12` flag wins, matching Unreal Engine's command-line parsing.
pub fn renderer_from_args(args: &str) -> Option<&'static str> {
    let mut chosen = None;
    for arg in args.split_whitespace() {
        match arg.to_ascii_lowercase().as_str() {
            "-dx11" | "-d3d11" => chosen = Some("dx11"),
            "-dx12" | "-d3d12" => chosen = Some("dx12"),
            _ => {}
        }
    }
    chosen
}

/// Appends `-dx11`/`-dx12` when the user's arguments don't specify a renderer.
pub fn ensure_renderer_arg(args: &str, renderer: &str) -> String {
    if renderer_from_args(args).is_some() {
        args.trim().to_string()
    } else if args.trim().is_empty() {
        format!("-{renderer}")
    } else {
        format!("{} -{}", args.trim(), renderer)
    }
}

fn launch_game(exe: &Path, args: &str, renderer: &str) -> std::io::Result<u32> {
    let mut command = Command::new(exe);
    for arg in args.split_whitespace() {
        command.arg(arg);
    }
    if let Some(dir) = exe.parent() {
        command.current_dir(dir);
    }
    command.env("CARSPAWNER_RENDERER", renderer);
    let child = command.spawn()?;
    Ok(child.id())
}

// Wait for the freshly launched game's window (or a few seconds of uptime). False only if it exits.
fn wait_for_game_window_or_exit(pid: u32, timeout_ms: u64) -> bool {
    let start = Instant::now();
    let timeout = Duration::from_millis(timeout_ms);
    while start.elapsed() < timeout {
        if !process_alive(pid) {
            log_line(&format!(
                "The game process (PID {pid}) exited before injection."
            ));
            return false;
        }
        if find_main_window(pid).is_some() {
            log_line(&format!("The game window was found (PID {pid})."));
            std::thread::sleep(Duration::from_millis(700));
            return process_alive(pid);
        }
        if start.elapsed() > Duration::from_secs(7) {
            log_line(&format!(
                "No game window after 7 seconds, but the process (PID {pid}) is alive; injecting anyway."
            ));
            return true;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    log_line(&format!(
        "Timed out waiting for the game window; the process (PID {pid}) is alive, trying to inject."
    ));
    process_alive(pid)
}

// ---------------------------------------------------------------------------
// DLL injection
// ---------------------------------------------------------------------------

pub enum InjectStatus {
    Ok,
    AlreadyLoaded,
    Failed,
}

pub struct InjectOutcome {
    pub status: InjectStatus,
    pub error: String,
}

struct OwnedHandle(HANDLE);
impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0 .0.is_null() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

struct RemoteAlloc {
    process: HANDLE,
    ptr: *mut c_void,
}
impl Drop for RemoteAlloc {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe {
                let _ = VirtualFreeEx(self.process, self.ptr, 0, MEM_RELEASE);
            }
        }
    }
}

fn os_error(code: u32) -> String {
    let text = std::io::Error::from_raw_os_error(code as i32).to_string();
    let text = text.trim().trim_end_matches('.').to_string();
    format!("{text} (code {code})")
}

fn inject_dll(pid: u32, dll_path: &Path) -> InjectOutcome {
    let fail = |error: String| InjectOutcome {
        status: InjectStatus::Failed,
        error,
    };

    if !dll_path.is_file() {
        return fail(format!("File not found: {}", dll_path.display()));
    }

    let access = PROCESS_CREATE_THREAD
        | PROCESS_QUERY_INFORMATION
        | PROCESS_VM_OPERATION
        | PROCESS_VM_WRITE
        | PROCESS_VM_READ
        | PROCESS_SYNCHRONIZE;
    let process = match unsafe { OpenProcess(access, false, pid) } {
        Ok(h) => OwnedHandle(h),
        Err(e) => {
            let code = e.code().0 as u32;
            let mut error = format!("OpenProcess: {}", os_error(code));
            if code == 5 {
                error.push_str(
                    ". If the game is running as administrator, run the injector as administrator as well.",
                );
            }
            return fail(error);
        }
    };

    let mut wow64 = BOOL(0);
    if unsafe { IsWow64Process(process.0, &mut wow64) }.is_ok() && wow64.as_bool() {
        return fail("The game is a 32-bit process while CarSpawner.dll is 64-bit.".to_string());
    }

    if is_module_loaded(pid, TARGET_MODULE) {
        return InjectOutcome {
            status: InjectStatus::AlreadyLoaded,
            error: String::new(),
        };
    }

    let wide: Vec<u16> = dll_path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let bytes = wide.len() * std::mem::size_of::<u16>();
    let remote = unsafe {
        VirtualAllocEx(
            process.0,
            None,
            bytes,
            MEM_COMMIT | MEM_RESERVE,
            PAGE_READWRITE,
        )
    };
    if remote.is_null() {
        return fail(format!(
            "VirtualAllocEx: {}",
            os_error(unsafe { GetLastError().0 })
        ));
    }
    let remote = RemoteAlloc {
        process: process.0,
        ptr: remote,
    };

    let mut written = 0usize;
    if let Err(e) = unsafe {
        WriteProcessMemory(
            process.0,
            remote.ptr,
            wide.as_ptr() as *const c_void,
            bytes,
            Some(&mut written),
        )
    } {
        return fail(format!(
            "WriteProcessMemory: {}",
            os_error(e.code().0 as u32)
        ));
    }
    if written != bytes {
        return fail(format!(
            "WriteProcessMemory wrote {written} of {bytes} bytes."
        ));
    }

    let kernel32 = unsafe { GetModuleHandleW(PCWSTR::from_raw(to_wide("kernel32.dll").as_ptr())) };
    let kernel32 = match kernel32 {
        Ok(h) => h,
        Err(e) => {
            return fail(format!(
                "GetModuleHandleW(kernel32.dll): {}",
                os_error(e.code().0 as u32)
            ))
        }
    };
    let Some(load_library) =
        (unsafe { GetProcAddress(kernel32, windows::core::s!("LoadLibraryW")) })
    else {
        return fail("Couldn't resolve LoadLibraryW in kernel32.dll.".to_string());
    };
    let start: LPTHREAD_START_ROUTINE = Some(unsafe {
        std::mem::transmute::<
            unsafe extern "system" fn() -> isize,
            unsafe extern "system" fn(*mut c_void) -> u32,
        >(load_library)
    });
    let thread = match unsafe {
        CreateRemoteThread(
            process.0,
            None,
            0,
            start,
            Some(remote.ptr as *const c_void),
            0,
            None,
        )
    } {
        Ok(h) => OwnedHandle(h),
        Err(e) => {
            let code = e.code().0 as u32;
            let mut error = format!("CreateRemoteThread: {}", os_error(code));
            if code == 5 {
                error.push_str(". Try running the injector as administrator.");
            }
            return fail(error);
        }
    };

    let wait = unsafe { WaitForSingleObject(thread.0, 20000) };
    if wait != WAIT_OBJECT_0 {
        return fail(
            "The remote LoadLibraryW thread did not finish within 20 seconds.".to_string(),
        );
    }
    let mut exit_code = 0u32;
    if let Err(e) = unsafe { GetExitCodeThread(thread.0, &mut exit_code) } {
        return fail(format!(
            "GetExitCodeThread: {}",
            os_error(e.code().0 as u32)
        ));
    }
    drop(remote);
    if exit_code == 0 {
        return fail(
            "LoadLibraryW returned 0 in the game process (the DLL wasn't loaded). Check CarSpawner.log next to the DLL; common causes are antivirus software or a bitness mismatch.".to_string(),
        );
    }
    InjectOutcome {
        status: InjectStatus::Ok,
        error: String::new(),
    }
}

// ---------------------------------------------------------------------------
// Launch / inject flow shared by the GUI and the command line
// ---------------------------------------------------------------------------

pub struct FlowOptions {
    pub launch_if_needed: bool,
    pub game_path: String,
    pub dll_path: PathBuf,
    pub launch_args: String,
    pub timeout_ms: u64,
    pub lang: Language,
    pub ini_path: PathBuf,
    /// `[Settings] Renderer` value: `auto`, `dx12` or `dx11`.
    pub preferred_renderer: String,
}

pub struct FlowResult {
    pub code: i32,
    pub pid: u32,
    pub already_loaded: bool,
    pub text: String,
}

pub fn run_flow(options: &FlowOptions) -> FlowResult {
    let s = injector_strings(options.lang);
    let mut lines: Vec<String> = Vec::new();
    macro_rules! say {
        ($($arg:tt)*) => {{
            let line = format!($($arg)*);
            log_line(&line);
            lines.push(line);
        }};
    }
    let finish = |code: i32, pid: u32, already_loaded: bool, lines: Vec<String>| FlowResult {
        code,
        pid,
        already_loaded,
        text: lines.join("\r\n"),
    };

    if !options.dll_path.is_file() {
        say!(
            "{}",
            s.flow_no_dll
                .replace("{path}", &options.dll_path.display().to_string())
        );
        say!("{}", s.flow_dll_hint);
        return finish(1, 0, false, lines);
    }

    let pid;
    let mut renderer: &'static str;
    let mut launched_here = false;
    let existing = find_game_process();

    if let Some((existing_pid, _)) = existing {
        pid = existing_pid;
        if options.launch_if_needed {
            say!(
                "{}",
                s.flow_already_running.replace("{pid}", &pid.to_string())
            );
        }
        renderer = wait_renderer(pid, Duration::from_millis(4000))
            .or_else(|| explicit_renderer(&options.preferred_renderer))
            .or_else(|| renderer_from_args(&options.launch_args))
            .unwrap_or("dx12");
    } else if !options.launch_if_needed {
        say!("{}", s.flow_not_running);
        return finish(2, 0, false, lines);
    } else {
        let game_path = PathBuf::from(trim_path(&options.game_path));
        if options.game_path.trim().is_empty() || !game_path.is_file() {
            say!("{}", s.flow_no_game);
            return finish(1, 0, false, lines);
        }
        let preferred = renderer_from_args(&options.launch_args)
            .or_else(|| explicit_renderer(&options.preferred_renderer))
            .unwrap_or("dx12");
        let args = ensure_renderer_arg(&options.launch_args, preferred);
        say!(
            "{}",
            s.flow_launching
                .replace("{path}", &game_path.display().to_string())
                .replace("{args}", &args)
        );
        match launch_game(&game_path, &args, preferred) {
            Ok(new_pid) => {
                pid = new_pid;
                renderer = preferred;
                launched_here = true;
                log_line(&format!(
                    "Game launched (PID {pid}), command line arguments: {args}"
                ));
                say!("{}", s.flow_started_wait.replace("{pid}", &pid.to_string()));
            }
            Err(e) => {
                say!("{}", s.flow_launch_failed.replace("{err}", &e.to_string()));
                return finish(3, 0, false, lines);
            }
        }
        if !wait_for_game_window_or_exit(pid, options.timeout_ms) {
            say!("{}", s.flow_exited_early);
            return finish(3, pid, false, lines);
        }
        say!("{}", s.flow_window_ready);
        if let Some(detected) = wait_renderer(pid, Duration::from_millis(1500)) {
            renderer = detected;
        } else if let Some(detected) = detect_renderer(pid) {
            renderer = detected;
        }
    }

    if is_module_loaded(pid, TARGET_MODULE) {
        say!(
            "{}",
            s.flow_already_injected.replace("{pid}", &pid.to_string())
        );
        return finish(0, pid, true, lines);
    }

    if !launched_here {
        say!("{}", s.flow_injecting);
    }
    log_line(&format!(
        "Selected renderer: {renderer}; writing [Runtime] Renderer to {}",
        options.ini_path.display()
    ));
    let _ = ini_set(&options.ini_path, "Runtime", "Renderer", renderer);

    match inject_dll(pid, &options.dll_path) {
        InjectOutcome {
            status: InjectStatus::Ok,
            ..
        } => {
            say!("{}", s.flow_success.replace("{pid}", &pid.to_string()));
            say!("{}", s.flow_success_hint);
            finish(0, pid, false, lines)
        }
        InjectOutcome {
            status: InjectStatus::AlreadyLoaded,
            ..
        } => {
            say!(
                "{}",
                s.flow_already_injected.replace("{pid}", &pid.to_string())
            );
            finish(0, pid, true, lines)
        }
        InjectOutcome {
            status: InjectStatus::Failed,
            error,
        } => {
            say!("{}", s.flow_inject_failed.replace("{err}", &error));
            finish(4, pid, false, lines)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_quotes_and_whitespace_around_paths() {
        assert_eq!(
            trim_path("  \"C:\\Games\\GTA III\\LibertyCity.exe\"  "),
            "C:\\Games\\GTA III\\LibertyCity.exe"
        );
        assert_eq!(
            trim_path("'C:\\Game\\LibertyCity.exe'"),
            "C:\\Game\\LibertyCity.exe"
        );
        assert_eq!(trim_path("  plain  "), "plain");
    }

    #[test]
    fn parses_vdf_pairs() {
        assert_eq!(
            vdf_pair("  \"path\"    \"D:\\\\SteamLibrary\""),
            Some(("path".to_string(), "D:\\SteamLibrary".to_string()))
        );
        assert_eq!(
            vdf_pair("\t\"installdir\"\t\t\"Grand Theft Auto III - The Definitive Edition\""),
            Some((
                "installdir".to_string(),
                "Grand Theft Auto III - The Definitive Edition".to_string()
            ))
        );
        assert_eq!(vdf_pair("\"libraryfolders\""), None);
        assert_eq!(vdf_pair("{"), None);
    }

    #[test]
    fn selects_renderer_from_arguments() {
        assert_eq!(renderer_from_args("-dx12"), Some("dx12"));
        assert_eq!(renderer_from_args("-dx11 -windowed"), Some("dx11"));
        assert_eq!(renderer_from_args("-dx12 -dx11"), Some("dx11"));
        assert_eq!(renderer_from_args("-windowed"), None);
        assert_eq!(explicit_renderer("DX11"), Some("dx11"));
        assert_eq!(explicit_renderer("auto"), None);
        assert_eq!(ensure_renderer_arg("-windowed", "dx12"), "-windowed -dx12");
        assert_eq!(
            ensure_renderer_arg("-dx11 -windowed", "dx12"),
            "-dx11 -windowed"
        );
        assert_eq!(ensure_renderer_arg("", "dx11"), "-dx11");
    }
}
