//! Game-thread integration: CTimer::Update detour, model streaming and the tank-cheat spawn call.
//!
//! All addresses are RVAs from `LibertyCity.exe` 1.0.112.48699928.

use crate::{notify, NoteKind, GAME_BASE, LAST_VEHICLE_ID, QUICK_KEY, SPAWN_QUEUE};
use car_spawner_core::strings::dll_strings;
use car_spawner_core::vehicles::find_by_id;
use detour::RawDetour;
use std::ffi::c_void;
use std::mem::transmute;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use windows::Win32::System::Diagnostics::Debug::FlushInstructionCache;
use windows::Win32::System::Memory::{
    VirtualProtect, PAGE_EXECUTE_READWRITE, PAGE_PROTECTION_FLAGS,
};
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

// ---------------------------------------------------------------------------
// Addresses and offsets (GTA III: The Definitive Edition 1.112.48699928)
// ---------------------------------------------------------------------------

const TIMER_UPDATE: usize = 0x10A6880; // void CTimer::Update()
const TANK_CHEAT: usize = 0x10876F0; // void() — GIVEUSATANK handler; spawns the model in its imm32
const TANK_MODEL_IMM: usize = 0x1087789; // imm32 inside "mov [model], 122" (Rhino)
const REQUEST_MODEL: usize = 0x112D440; // void CStreaming::RequestModel(int model, int flags, int)
const LOAD_ALL_REQUESTED: usize = 0x112EBD0; // void CStreaming::LoadAllRequestedModels(bool)
const MODEL_LOADED: usize = 0x5086380; // uint8 streaming state per model, stride 32 (1 = loaded)
const PLAYER_IN_FOCUS: usize = 0x4FC306F; // uint8 index into CPlayerInfo[2]
const PLAYERS: usize = 0x516E060; // CPlayerInfo[2]
const INFO_STRIDE: usize = 0x178; // sizeof(CPlayerInfo)

const DEFAULT_TANK_MODEL: i32 = 122; // Rhino

const SIG_TIMER_UPDATE: &[u8] = &[
    0x48, 0x89, 0x5c, 0x24, 0x08, 0x57, 0x48, 0x83, 0xec, 0x50, 0x8b, 0x05, 0x24, 0x3d, 0xf9, 0x03,
];
const SIG_TANK_CHEAT: &[u8] = &[
    0x48, 0x89, 0x5c, 0x24, 0x18, 0x55, 0x57, 0x41, 0x56, 0x48, 0x8d, 0x6c, 0x24, 0xb9, 0x48, 0x81,
];
const SIG_TANK_IMM: &[u8] = &[0xc7, 0x05, 0x4b, 0x01, 0xce, 0x03, 0x7a, 0x00, 0x00, 0x00];
const SIG_REQUEST_MODEL: &[u8] = &[
    0x40, 0x55, 0x56, 0x41, 0x54, 0x41, 0x55, 0x48, 0x8d, 0xac, 0x24, 0x48,
];
const SIG_LOAD_ALL: &[u8] = &[
    0x40, 0x53, 0x48, 0x83, 0xec, 0x20, 0x48, 0x8b, 0x0d, 0x03, 0x36, 0x2a,
];

#[inline]
fn base() -> usize {
    GAME_BASE.load(Ordering::Relaxed)
}

fn check_bytes(rva: usize, signature: &[u8]) -> bool {
    let addr = base().wrapping_add(rva);
    if base() == 0 || addr < base() {
        return false;
    }
    let bytes = unsafe { std::slice::from_raw_parts(addr as *const u8, signature.len()) };
    bytes == signature
}

pub fn verify_build() -> bool {
    if base() == 0 {
        return false;
    }
    let checks: [(&str, usize, &[u8]); 5] = [
        ("CTimer::Update", TIMER_UPDATE, SIG_TIMER_UPDATE),
        ("TankCheat", TANK_CHEAT, SIG_TANK_CHEAT),
        ("TankModelImm-6", TANK_MODEL_IMM - 6, SIG_TANK_IMM),
        ("CStreaming::RequestModel", REQUEST_MODEL, SIG_REQUEST_MODEL),
        (
            "CStreaming::LoadAllRequestedModels",
            LOAD_ALL_REQUESTED,
            SIG_LOAD_ALL,
        ),
    ];
    let mut ok = true;
    for (name, rva, sig) in checks {
        if !check_bytes(rva, sig) {
            crate::logline!(
                "Build check FAILED: {name} at RVA 0x{rva:X} does not match LibertyCity.exe 1.112.48699928."
            );
            ok = false;
        }
    }
    ok
}

// ---------------------------------------------------------------------------
// CTimer::Update detour
// ---------------------------------------------------------------------------

type TimerUpdateFn = unsafe extern "system" fn();

struct DetourHolder(RawDetour);
// The detour is only ever read (trampoline pointer) after being stored, and RawDetour is internally synchronised.
unsafe impl Send for DetourHolder {}
unsafe impl Sync for DetourHolder {}

static TIMER_DETOUR: OnceLock<DetourHolder> = OnceLock::new();

unsafe extern "system" fn hooked_timer_update() {
    if let Some(holder) = TIMER_DETOUR.get() {
        let trampoline: TimerUpdateFn = transmute(holder.0.trampoline());
        trampoline();
    }
    on_game_tick();
}

pub fn install_hooks() -> Result<(), String> {
    let target = base().wrapping_add(TIMER_UPDATE) as *const ();
    let detour = unsafe { RawDetour::new(target, hooked_timer_update as *const ()) }
        .map_err(|e| format!("RawDetour::new failed: {e:?}"))?;
    unsafe { detour.enable() }.map_err(|e| format!("RawDetour::enable failed: {e:?}"))?;
    let _ = TIMER_DETOUR.set(DetourHolder(detour));
    Ok(())
}

// ---------------------------------------------------------------------------
// Per-tick work on the game thread
// ---------------------------------------------------------------------------

static QUICK_PREV_DOWN: AtomicBool = AtomicBool::new(false);

fn key_down(vk: u16) -> bool {
    if vk == 0 {
        return false;
    }
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

fn poll_quick_spawn() {
    let vk = QUICK_KEY.load(Ordering::Relaxed);
    let down = vk != 0 && crate::game_window_foreground() && key_down(vk);
    let was_down = QUICK_PREV_DOWN.swap(down, Ordering::Relaxed);
    if down && !was_down {
        let id = LAST_VEHICLE_ID.load(Ordering::Relaxed);
        if find_by_id(id).is_some() {
            SPAWN_QUEUE
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push_back(id);
        }
    }
}

/// Called after every CTimer::Update on the game thread.
pub fn on_game_tick() {
    poll_quick_spawn();
    let pending: Vec<u16> = {
        let mut queue = SPAWN_QUEUE.lock().unwrap_or_else(|e| e.into_inner());
        queue.drain(..).collect()
    };
    for id in pending {
        spawn_vehicle(id);
    }
}

fn player_ped() -> *mut c_void {
    unsafe {
        let mut idx = *((base() + PLAYER_IN_FOCUS) as *const u8) as usize;
        if idx > 1 {
            idx = 0;
        }
        let info = (base() + PLAYERS + idx * INFO_STRIDE) as *const *mut c_void;
        *info
    }
}

struct TankImmediateGuard {
    ptr: *mut i32,
    old_protect: PAGE_PROTECTION_FLAGS,
}

impl Drop for TankImmediateGuard {
    fn drop(&mut self) {
        unsafe {
            std::ptr::write_volatile(self.ptr, DEFAULT_TANK_MODEL);
            let _ = FlushInstructionCache(GetCurrentProcess(), Some(self.ptr as *const c_void), 4);
            let mut ignored = PAGE_PROTECTION_FLAGS(0);
            let _ = VirtualProtect(self.ptr as *const c_void, 4, self.old_protect, &mut ignored);
        }
    }
}

/// Calls the game's tank-cheat handler with its hard-coded model immediate temporarily replaced by `model`.
unsafe fn call_tank_cheat(model: u16) {
    let imm = base().wrapping_add(TANK_MODEL_IMM) as *mut i32;
    let mut old = PAGE_PROTECTION_FLAGS(0);
    if VirtualProtect(imm as *const c_void, 4, PAGE_EXECUTE_READWRITE, &mut old).is_err() {
        crate::logline!("VirtualProtect failed for TankModelImm.");
        return;
    }
    let _guard = TankImmediateGuard {
        ptr: imm,
        old_protect: old,
    };
    std::ptr::write_volatile(imm, model as i32);
    let _ = FlushInstructionCache(GetCurrentProcess(), Some(imm as *const c_void), 4);
    let cheat: unsafe extern "system" fn() = transmute(base().wrapping_add(TANK_CHEAT));
    cheat();
}

fn spawn_vehicle(id: u16) {
    let Some((_, vehicle)) = find_by_id(id) else {
        crate::logline!("Spawn cancelled: unknown vehicle ID {id}.");
        return;
    };
    let strings = dll_strings(crate::language());

    if player_ped().is_null() {
        crate::logline!("Spawn cancelled: player ped is not available yet (model {id}).");
        let text = strings.load_game_first.to_string();
        notify(text, NoteKind::Error);
        return;
    }

    crate::logline!("Requesting model {} ({})...", id, vehicle.name);
    unsafe {
        let request: unsafe extern "system" fn(i32, i32, i32) =
            transmute(base().wrapping_add(REQUEST_MODEL));
        request(id as i32, 0, 0);
        let load_all: unsafe extern "system" fn(bool) =
            transmute(base().wrapping_add(LOAD_ALL_REQUESTED));
        load_all(false);

        let state = *((base() + MODEL_LOADED + id as usize * 32) as *const u8);
        if state != 1 {
            crate::logline!(
                "Model {} ({}) failed to load (streaming state {}).",
                id,
                vehicle.name,
                state
            );
            notify(
                strings.spawn_failed.replace("{name}", vehicle.name),
                NoteKind::Error,
            );
            return;
        }

        call_tank_cheat(id);
    }

    crate::logline!("Spawned model {} ({}).", id, vehicle.name);
    notify(
        strings.spawned.replace("{name}", vehicle.name),
        NoteKind::Success,
    );
}
