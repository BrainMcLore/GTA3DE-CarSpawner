//! GTA III: The Definitive Edition — Car Spawner Injector (Rust, open source).
//!
//! Double-click for the GUI, or use the command line:
//!   CarSpawnerInjector.exe --launch [--silent]
//!   CarSpawnerInjector.exe --inject [--silent]
//!   CarSpawnerInjector.exe --launch --game "C:\...\LibertyCity.exe" --args "-dx11" --lang en --silent

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(non_snake_case)]

mod core;
mod gui;

use crate::core::{FlowOptions, Paths};
use car_spawner_core::config::Config;
use car_spawner_core::lang::Language;
use car_spawner_core::strings::injector_strings;
use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND, MB_TOPMOST,
    MESSAGEBOX_STYLE,
};

#[derive(Default)]
struct CliOptions {
    launch: bool,
    inject: bool,
    gui: bool,
    silent: bool,
    help: bool,
    game_path: Option<String>,
    dll_path: Option<PathBuf>,
    args: Option<String>,
    lang: Option<String>,
    timeout_ms: u64,
}

enum ParseError {
    UnknownArg(String),
    MissingValue(String),
    BadTimeout(String),
}

fn parse_cli() -> Result<CliOptions, ParseError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut opts = CliOptions {
        timeout_ms: 90_000,
        ..Default::default()
    };
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        let lower = arg.to_ascii_lowercase();
        let take_value = |i: &mut usize| -> Result<String, ParseError> {
            *i += 1;
            args.get(*i)
                .cloned()
                .ok_or_else(|| ParseError::MissingValue(arg.clone()))
        };
        match lower.as_str() {
            "--launch" => opts.launch = true,
            "--inject" => opts.inject = true,
            "--gui" => opts.gui = true,
            "--silent" => opts.silent = true,
            "--help" | "/?" | "-h" => opts.help = true,
            "--game" => opts.game_path = Some(core::trim_path(&take_value(&mut i)?)),
            "--dll" => opts.dll_path = Some(PathBuf::from(core::trim_path(&take_value(&mut i)?))),
            "--args" => opts.args = Some(take_value(&mut i)?),
            "--lang" => opts.lang = Some(take_value(&mut i)?),
            "--timeout" => {
                let value = take_value(&mut i)?;
                let sec = value
                    .parse::<u64>()
                    .map_err(|_| ParseError::BadTimeout(value.clone()))?;
                opts.timeout_ms = sec.clamp(1, 600) * 1000;
            }
            _ => return Err(ParseError::UnknownArg(arg.clone())),
        }
        i += 1;
    }
    Ok(opts)
}

fn message_box(text: &str, caption: &str, style: MESSAGEBOX_STYLE) {
    let text_w = core::to_wide(text);
    let caption_w = core::to_wide(caption);
    unsafe {
        MessageBoxW(
            None,
            PCWSTR::from_raw(text_w.as_ptr()),
            PCWSTR::from_raw(caption_w.as_ptr()),
            style | MB_OK | MB_SETFOREGROUND | MB_TOPMOST,
        );
    }
}

fn show_help(lang: Language, silent: bool) {
    let s = injector_strings(lang);
    core::log_line(s.cli_help);
    if !silent {
        message_box(
            s.cli_help,
            &format!(
                "Car Spawner Injector {}",
                car_spawner_core::version_string()
            ),
            MB_ICONINFORMATION,
        );
    }
}

fn parse_error_text(err: &ParseError, lang: Language) -> String {
    let s = injector_strings(lang);
    match err {
        ParseError::UnknownArg(arg) => s.err_unknown_arg.replace("{arg}", arg),
        ParseError::MissingValue(arg) => s.err_missing_value.replace("{arg}", arg),
        ParseError::BadTimeout(value) => format!("--timeout: invalid number of seconds: {value}"),
    }
}

fn real_main() -> i32 {
    let paths = Paths::new();
    core::init_logger(&paths.log);

    let opts = match parse_cli() {
        Ok(o) => o,
        Err(e) => {
            let cfg = Config::load(&paths.ini);
            let system_lang = unsafe { GetUserDefaultUILanguage() };
            let lang = Language::from_setting(&cfg.language, system_lang);
            let message = parse_error_text(&e, lang);
            core::log_line(&format!("Argument error: {message}"));
            if !std::env::args().any(|a| a == "--silent") {
                message_box(&message, injector_strings(lang).dialog_title, MB_ICONERROR);
            }
            return 1;
        }
    };

    let config = Config::load(&paths.ini);
    let _ = Config::ensure_defaults(&paths.ini);
    let system_lang = unsafe { GetUserDefaultUILanguage() };
    let lang_setting = opts.lang.clone().unwrap_or_else(|| config.language.clone());
    let lang = Language::from_setting(&lang_setting, system_lang);

    if opts.help {
        show_help(lang, opts.silent);
        return 0;
    }

    // GUI mode: no --launch / --inject.
    if !opts.launch && !opts.inject {
        return match gui::run(paths) {
            Ok(()) => 0,
            Err(e) => {
                let s = injector_strings(lang);
                let text = format!("{}\n\n{e:?}", s.error_thread);
                core::log_line(&format!("GUI error: {e:?}"));
                message_box(&text, s.dialog_title, MB_ICONERROR);
                1
            }
        };
    }

    // Command-line mode.
    let launch = opts.launch;
    core::log_line("===== CarSpawnerInjector (command line) =====");
    let mut game_path = opts.game_path.clone().unwrap_or_default();
    if game_path.is_empty() && launch {
        let from_config = core::trim_path(&config.game_path);
        if !from_config.is_empty() && Path::new(&from_config).is_file() {
            game_path = from_config;
        } else if let Some(detected) = core::detect_game_path(&paths) {
            game_path = detected.display().to_string();
        }
    }
    let dll_path = match &opts.dll_path {
        Some(p) => {
            if p.is_absolute() {
                p.clone()
            } else {
                std::env::current_dir()
                    .map(|d| d.join(p))
                    .unwrap_or_else(|_| p.clone())
            }
        }
        None => core::resolve_dll_path(&paths, &config),
    };
    let launch_args = opts.args.clone().unwrap_or_else(|| {
        if config.launch_args.trim().is_empty() {
            "-dx12".to_string()
        } else {
            config.launch_args.clone()
        }
    });

    let options = FlowOptions {
        launch_if_needed: launch,
        game_path,
        dll_path,
        launch_args,
        timeout_ms: opts.timeout_ms,
        lang,
        ini_path: paths.ini.clone(),
        preferred_renderer: config.renderer.clone(),
    };
    let result = core::run_flow(&options);
    core::log_line(&format!("Result code: {}", result.code));

    if !opts.silent {
        let s = injector_strings(lang);
        let style = if result.code == 0 {
            MB_ICONINFORMATION
        } else {
            MB_ICONERROR
        };
        message_box(&result.text, s.dialog_title, style);
    }
    result.code
}

fn main() {
    std::process::exit(real_main());
}
