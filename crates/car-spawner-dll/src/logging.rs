//! Tiny append-only logger writing `CarSpawner.log` next to the DLL.
//! The file is opened for each line so players can read it while the game is running.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static LOG_PATH: OnceLock<PathBuf> = OnceLock::new();

pub fn init(path: &Path) {
    // Truncate the previous session's log. Fall back to %TEMP% if the DLL folder is read-only.
    let chosen = if OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(path)
        .is_ok()
    {
        path.to_path_buf()
    } else {
        std::env::temp_dir().join("CarSpawner.log")
    };
    let _ = fs::write(&chosen, b"");
    let _ = LOG_PATH.set(chosen);
}

fn timestamp() -> String {
    let st = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        st.wHour, st.wMinute, st.wSecond, st.wMilliseconds
    )
}

pub fn log(message: &str) {
    let Some(path) = LOG_PATH.get() else {
        return;
    };
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "[{}] {}", timestamp(), message);
    }
}

#[macro_export]
macro_rules! logline {
    ($($arg:tt)*) => {
        $crate::logging::log(&format!($($arg)*))
    };
}
