//! Shared, platform-agnostic data and helpers for GTA3DE CarSpawner.
//!
//! Used by both `car-spawner-dll` (in-game overlay) and `car-spawner-injector` (launcher/injector).

pub mod atlas;
pub mod config;
pub mod keys;
pub mod lang;
pub mod strings;
pub mod vehicles;

pub const GAME_EXE: &str = "LibertyCity.exe";
pub const GAME_VERSION: &str = "1.112.48699928";
pub const DLL_FILE: &str = "CarSpawner.dll";

pub fn version_string() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
