//! Native Windows GUI for the injector, built with `native-windows-gui`.

use crate::core::{self, FlowOptions, FlowResult, Paths};
use car_spawner_core::config::{ini_set, ini_set_many, Config};
use car_spawner_core::lang::Language;
use car_spawner_core::strings::{injector_strings, InjectorStrings};
use native_windows_gui as nwg;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use windows::Win32::Globalization::GetUserDefaultUILanguage;

const COLOR_COMBO_LANG: [&str; 2] = ["Русский", "English"];
const COLOR_COMBO_RENDERER: [&str; 2] = ["DX12", "DX11"];

pub struct GuiState {
    window: nwg::Window,
    _fonts: Vec<nwg::Font>,

    lbl_title: nwg::Label,
    lbl_subtitle: nwg::Label,
    lbl_path_group: nwg::Label,
    edit_path: nwg::TextInput,
    btn_browse: nwg::Button,
    lbl_lang: nwg::Label,
    combo_lang: nwg::ComboBox<String>,
    lbl_renderer: nwg::Label,
    combo_renderer: nwg::ComboBox<String>,
    btn_launch: nwg::Button,
    btn_inject: nwg::Button,
    lbl_status: nwg::Label,
    txt_log: nwg::TextBox,
    lbl_footer: nwg::Label,

    dialog: nwg::FileDialog,
    _timer: nwg::AnimationTimer,
    notice_sender: nwg::NoticeSender,

    paths: Paths,
    lang: Cell<Language>,
    busy: Cell<bool>,
    injected_pid: Cell<u32>,
    status_hold_until: Cell<u64>,
    log_entries: RefCell<Vec<String>>,

    tx: Sender<FlowResult>,
    rx: RefCell<Receiver<FlowResult>>,
    handler: RefCell<Option<nwg::EventHandler>>,
}

fn filters_string(s: &InjectorStrings) -> String {
    // NWG expects every `|`-separated item to look like "Description (*.ext;*.ext)".
    format!(
        "LibertyCity.exe (*.exe)|{}|{} (*.*)",
        s.filter_exe, s.filter_all
    )
}

fn build_log_text(state: &GuiState, s: &InjectorStrings) -> String {
    let entries = state.log_entries.borrow();
    if entries.is_empty() {
        format!("{}\n\n{}", s.controls_text, s.log_header)
    } else {
        format!(
            "{}\n\n{}\n{}",
            s.controls_text,
            s.log_header,
            entries.join("\n")
        )
    }
}

fn set_log_text(state: &GuiState, text: &str) {
    // Win32 multiline EDIT controls need CRLF line endings; NWG ships a converter for that.
    state.txt_log.set_text_unix2dos(text);
}

fn apply_language(state: &GuiState, lang: Language) {
    let s = injector_strings(lang);
    state.window.set_text(s.window_title);
    state.lbl_title.set_text(s.header_title);
    state.lbl_subtitle.set_text(s.header_subtitle);
    state.lbl_path_group.set_text(s.path_group);
    state.btn_browse.set_text(s.browse);
    state.lbl_lang.set_text(s.language_label);
    state.lbl_renderer.set_text(s.renderer_label);
    state.btn_launch.set_text(s.launch);
    state.btn_inject.set_text(s.inject);
    state.lbl_footer.set_text(s.footer);
    state.dialog.set_title(s.browse_title);
    let _ = state.dialog.set_filters(&filters_string(s));
    set_log_text(state, &build_log_text(state, s));
}

fn set_busy_controls(state: &GuiState, enabled: bool) {
    state.edit_path.set_enabled(enabled);
    state.btn_browse.set_enabled(enabled);
    state.btn_launch.set_enabled(enabled);
    state.combo_lang.set_enabled(enabled);
    state.combo_renderer.set_enabled(enabled);
    state.btn_inject.set_enabled(enabled);
}

fn refresh_status(state: &GuiState, force: bool) {
    if state.busy.get() {
        return;
    }
    let running = core::find_game_process();
    let injected = state.injected_pid.get();
    if injected != 0 {
        match &running {
            Some((pid, _)) if *pid == injected => {}
            _ => state.injected_pid.set(0),
        }
    }
    let is_running = running.is_some();
    state.btn_inject.set_enabled(is_running);

    let now = core::tick_ms();
    if !force && now < state.status_hold_until.get() {
        return;
    }
    let s = injector_strings(state.lang.get());
    let text = match running {
        Some((pid, _)) if state.injected_pid.get() == pid => {
            s.status_injected_ready.replace("{pid}", &pid.to_string())
        }
        Some((pid, _)) => s.status_running.replace("{pid}", &pid.to_string()),
        None => s.status_not_running.to_string(),
    };
    state
        .lbl_status
        .set_text(&format!("{}{}", s.status_prefix, text));
}

fn on_browse(state: &Rc<GuiState>) {
    let s = injector_strings(state.lang.get());
    let current = core::trim_path(&state.edit_path.text());
    if let Some(parent) = Path::new(&current).parent() {
        if parent.is_dir() {
            let _ = state
                .dialog
                .set_default_folder(&parent.display().to_string());
        }
    }
    state.dialog.set_title(s.browse_title);
    let _ = state.dialog.set_filters(&filters_string(s));
    if state.dialog.run(Some(&state.window)) {
        if let Ok(item) = state.dialog.get_selected_item() {
            let path = PathBuf::from(item);
            let text = path.display().to_string();
            state.edit_path.set_text(&text);
            let _ = ini_set(&state.paths.ini, "Injector", "GamePath", &text);
            core::log_line(&format!("Selected game path: {text}"));
            state.status_hold_until.set(0);
            refresh_status(state, true);
        }
    }
}

fn start_task(state: &Rc<GuiState>, launch: bool) {
    if state.busy.get() {
        return;
    }
    let s = injector_strings(state.lang.get());
    let game_path = core::trim_path(&state.edit_path.text());
    if launch && (game_path.is_empty() || !Path::new(&game_path).is_file()) {
        nwg::modal_info_message(&state.window, s.dialog_title, s.warn_no_game);
        state.edit_path.set_focus();
        return;
    }

    let config = Config::load(&state.paths.ini);
    let dll_path = core::resolve_dll_path(&state.paths, &config);
    if !dll_path.is_file() {
        nwg::modal_error_message(&state.window, s.dialog_title, s.error_no_dll);
        return;
    }
    if !game_path.is_empty() && Path::new(&game_path).is_file() {
        let _ = ini_set(&state.paths.ini, "Injector", "GamePath", &game_path);
    }
    if !state.paths.ini.exists() {
        let _ = Config::ensure_defaults(&state.paths.ini);
    }

    let launch_args = if config.launch_args.trim().is_empty() {
        "-dx12".to_string()
    } else {
        config.launch_args.clone()
    };
    let options = FlowOptions {
        launch_if_needed: launch,
        game_path,
        dll_path,
        launch_args,
        timeout_ms: 90_000,
        lang: state.lang.get(),
        ini_path: state.paths.ini.clone(),
        preferred_renderer: config.renderer.clone(),
    };

    state.busy.set(true);
    set_busy_controls(state, false);
    state.status_hold_until.set(0);
    let busy_text = if launch {
        s.status_launching
    } else {
        s.status_injecting
    };
    state
        .lbl_status
        .set_text(&format!("{}{}", s.status_prefix, busy_text));

    let tx = state.tx.clone();
    let notice = state.notice_sender;
    std::thread::spawn(move || {
        let result = core::run_flow(&options);
        let _ = tx.send(result);
        notice.notice();
    });
}

fn finish_task(state: &Rc<GuiState>, result: FlowResult) {
    state.busy.set(false);
    set_busy_controls(state, true);
    let s = injector_strings(state.lang.get());

    {
        let mut entries = state.log_entries.borrow_mut();
        entries.push("──────────────────────────────────────────────".to_string());
        for line in result.text.lines() {
            entries.push(line.trim_end_matches('\r').to_string());
        }
        if entries.len() > 240 {
            let overflow = entries.len() - 240;
            entries.drain(..overflow);
        }
    }
    set_log_text(state, &build_log_text(state, s));

    let now = core::tick_ms();
    if result.code == 0 {
        state.injected_pid.set(result.pid);
        state.status_hold_until.set(now + 60_000);
        let text = if result.already_loaded {
            s.status_already.replace("{pid}", &result.pid.to_string())
        } else {
            s.status_injected_ready
                .replace("{pid}", &result.pid.to_string())
        };
        state
            .lbl_status
            .set_text(&format!("{}{}", s.status_prefix, text));
        core::bring_game_to_foreground();
    } else {
        state.status_hold_until.set(now + 60_000);
        state
            .lbl_status
            .set_text(&format!("{}{}", s.status_prefix, s.status_failed));
        if result.code == 2 {
            state.injected_pid.set(0);
        }
    }
    refresh_status(state, false);
}

fn on_notices(state: &Rc<GuiState>) {
    let results: Vec<FlowResult> = {
        let rx = state.rx.borrow();
        rx.try_iter().collect()
    };
    for result in results {
        finish_task(state, result);
    }
}

fn on_language_changed(state: &Rc<GuiState>) {
    let Some(selection) = state.combo_lang.selection() else {
        return;
    };
    let new_lang = if selection == 0 {
        Language::Ru
    } else {
        Language::En
    };
    if new_lang == state.lang.get() {
        return;
    }
    state.lang.set(new_lang);
    let _ = ini_set(&state.paths.ini, "Settings", "Language", new_lang.code());
    core::log_line(&format!(
        "Interface language changed to {}.",
        new_lang.code()
    ));
    apply_language(state, new_lang);
    state.status_hold_until.set(0);
    refresh_status(state, true);
}

fn on_renderer_changed(state: &Rc<GuiState>) {
    let Some(selection) = state.combo_renderer.selection() else {
        return;
    };
    let renderer = if selection == 0 { "dx12" } else { "dx11" };
    let arg = format!("-{renderer}");
    let _ = ini_set_many(
        &state.paths.ini,
        &[
            ("Settings", "Renderer", renderer),
            ("Injector", "LaunchArgs", &arg),
        ],
    );
    core::log_line(&format!("Launch renderer set to {renderer}."));
}

fn handle_event(
    state: &Rc<GuiState>,
    event: nwg::Event,
    _data: nwg::EventData,
    handle: nwg::ControlHandle,
) {
    match event {
        nwg::Event::OnButtonClick => {
            if handle == state.btn_browse.handle {
                on_browse(state);
            } else if handle == state.btn_launch.handle {
                start_task(state, true);
            } else if handle == state.btn_inject.handle {
                start_task(state, false);
            }
        }
        nwg::Event::OnComboxBoxSelection => {
            if handle == state.combo_lang.handle {
                on_language_changed(state);
            } else if handle == state.combo_renderer.handle {
                on_renderer_changed(state);
            }
        }
        nwg::Event::OnNotice => on_notices(state),
        nwg::Event::OnTimerTick => refresh_status(state, false),
        nwg::Event::OnWindowClose => {
            if state.busy.get() {
                let s = injector_strings(state.lang.get());
                nwg::modal_info_message(&state.window, s.dialog_title, s.busy_close);
            } else {
                nwg::stop_thread_dispatch();
            }
        }
        _ => {}
    }
}

pub fn run(paths: Paths) -> Result<(), nwg::NwgError> {
    nwg::init()?;
    let _ = nwg::Font::set_global_family("Segoe UI");

    let config = Config::load(&paths.ini);
    let _ = Config::ensure_defaults(&paths.ini);

    // Initial language.
    let system_lang = unsafe { GetUserDefaultUILanguage() };
    let lang = Language::from_setting(&config.language, system_lang);
    let s = injector_strings(lang);

    // Initial game path: configured -> auto-detected.
    let mut initial_path = core::trim_path(&config.game_path);
    if initial_path.is_empty() || !Path::new(&initial_path).is_file() {
        if let Some(detected) = core::detect_game_path(&paths) {
            initial_path = detected.display().to_string();
        } else {
            initial_path.clear();
        }
    }
    if !initial_path.is_empty() {
        let _ = ini_set(&paths.ini, "Injector", "GamePath", &initial_path);
    }

    // Initial renderer choice (DX12 unless the launch arguments/config ask for DX11).
    let renderer_idx = if core::renderer_from_args(&config.launch_args) == Some("dx11")
        || (core::renderer_from_args(&config.launch_args).is_none()
            && config.renderer.eq_ignore_ascii_case("dx11"))
    {
        1
    } else {
        0
    };
    let lang_idx = if lang == Language::Ru { 0 } else { 1 };

    // Fonts.
    let mut title_font = nwg::Font::default();
    let mut bold_font = nwg::Font::default();
    let mut button_font = nwg::Font::default();
    let mut normal_font = nwg::Font::default();
    nwg::Font::builder()
        .family("Segoe UI")
        .size(20)
        .weight(700)
        .build(&mut title_font)?;
    nwg::Font::builder()
        .family("Segoe UI")
        .size(10)
        .weight(700)
        .build(&mut bold_font)?;
    nwg::Font::builder()
        .family("Segoe UI")
        .size(11)
        .weight(600)
        .build(&mut button_font)?;
    nwg::Font::builder()
        .family("Segoe UI")
        .size(10)
        .weight(400)
        .build(&mut normal_font)?;

    // Window.
    let mut window = nwg::Window::default();
    nwg::Window::builder()
        .flags(nwg::WindowFlags::WINDOW | nwg::WindowFlags::VISIBLE)
        .size((700, 624))
        .center(true)
        .title(s.window_title)
        .build(&mut window)?;

    // Header labels.
    let mut lbl_title = nwg::Label::default();
    nwg::Label::builder()
        .text(s.header_title)
        .position((18, 14))
        .size((664, 30))
        .font(Some(&title_font))
        .parent(&window)
        .build(&mut lbl_title)?;
    let mut lbl_subtitle = nwg::Label::default();
    nwg::Label::builder()
        .text(s.header_subtitle)
        .position((18, 44))
        .size((664, 22))
        .font(Some(&normal_font))
        .parent(&window)
        .build(&mut lbl_subtitle)?;
    let mut lbl_path_group = nwg::Label::default();
    nwg::Label::builder()
        .text(s.path_group)
        .position((18, 76))
        .size((664, 20))
        .font(Some(&bold_font))
        .parent(&window)
        .build(&mut lbl_path_group)?;

    // Game path.
    let mut edit_path = nwg::TextInput::default();
    nwg::TextInput::builder()
        .text(&initial_path)
        .limit(1024)
        .position((18, 99))
        .size((566, 24))
        .font(Some(&normal_font))
        .parent(&window)
        .build(&mut edit_path)?;
    let mut btn_browse = nwg::Button::default();
    nwg::Button::builder()
        .text(s.browse)
        .position((590, 98))
        .size((92, 26))
        .font(Some(&normal_font))
        .parent(&window)
        .build(&mut btn_browse)?;

    // Language and renderer selectors.
    let mut lbl_lang = nwg::Label::default();
    nwg::Label::builder()
        .text(s.language_label)
        .position((18, 140))
        .size((130, 22))
        .font(Some(&normal_font))
        .parent(&window)
        .build(&mut lbl_lang)?;
    let mut combo_lang = nwg::ComboBox::default();
    nwg::ComboBox::builder()
        .collection(COLOR_COMBO_LANG.iter().map(|s| s.to_string()).collect())
        .selected_index(Some(lang_idx))
        .position((152, 136))
        .size((146, 26))
        .font(Some(&normal_font))
        .parent(&window)
        .build(&mut combo_lang)?;
    let mut lbl_renderer = nwg::Label::default();
    nwg::Label::builder()
        .text(s.renderer_label)
        .position((338, 140))
        .size((110, 22))
        .font(Some(&normal_font))
        .parent(&window)
        .build(&mut lbl_renderer)?;
    let mut combo_renderer = nwg::ComboBox::default();
    nwg::ComboBox::builder()
        .collection(COLOR_COMBO_RENDERER.iter().map(|s| s.to_string()).collect())
        .selected_index(Some(renderer_idx))
        .position((454, 136))
        .size((100, 26))
        .font(Some(&normal_font))
        .parent(&window)
        .build(&mut combo_renderer)?;

    // Action buttons.
    let mut btn_launch = nwg::Button::default();
    nwg::Button::builder()
        .text(s.launch)
        .position((18, 176))
        .size((306, 38))
        .font(Some(&button_font))
        .parent(&window)
        .build(&mut btn_launch)?;
    let mut btn_inject = nwg::Button::default();
    nwg::Button::builder()
        .text(s.inject)
        .position((336, 176))
        .size((286, 38))
        .font(Some(&button_font))
        .parent(&window)
        .build(&mut btn_inject)?;

    // Status + log.
    let mut lbl_status = nwg::Label::default();
    nwg::Label::builder()
        .text("")
        .position((18, 224))
        .size((664, 22))
        .font(Some(&normal_font))
        .parent(&window)
        .build(&mut lbl_status)?;
    let mut txt_log = nwg::TextBox::default();
    nwg::TextBox::builder()
        .text("")
        .position((18, 254))
        .size((664, 308))
        .flags(
            nwg::TextBoxFlags::VSCROLL | nwg::TextBoxFlags::VISIBLE | nwg::TextBoxFlags::TAB_STOP,
        )
        .readonly(true)
        .font(Some(&normal_font))
        .parent(&window)
        .build(&mut txt_log)?;
    let mut lbl_footer = nwg::Label::default();
    nwg::Label::builder()
        .text(s.footer)
        .position((18, 572))
        .size((664, 38))
        .font(Some(&normal_font))
        .parent(&window)
        .build(&mut lbl_footer)?;

    // File dialog, timer, notice.
    let mut dialog = nwg::FileDialog::default();
    nwg::FileDialog::builder()
        .title(s.browse_title)
        .action(nwg::FileDialogAction::Open)
        .filters(filters_string(s))
        .build(&mut dialog)?;
    let mut timer = nwg::AnimationTimer::default();
    nwg::AnimationTimer::builder()
        .parent(&window)
        .interval(std::time::Duration::from_millis(500))
        .active(true)
        .build(&mut timer)?;
    let mut notice = nwg::Notice::default();
    nwg::Notice::builder().parent(&window).build(&mut notice)?;
    let notice_sender = notice.sender();

    let (tx, rx) = mpsc::channel::<FlowResult>();

    let state = Rc::new(GuiState {
        window,
        _fonts: vec![title_font, bold_font, button_font, normal_font],
        lbl_title,
        lbl_subtitle,
        lbl_path_group,
        edit_path,
        btn_browse,
        lbl_lang,
        combo_lang,
        lbl_renderer,
        combo_renderer,
        btn_launch,
        btn_inject,
        lbl_status,
        txt_log,
        lbl_footer,
        dialog,
        _timer: timer,
        notice_sender,
        paths: paths.clone(),
        lang: Cell::new(lang),
        busy: Cell::new(false),
        injected_pid: Cell::new(0),
        status_hold_until: Cell::new(0),
        log_entries: RefCell::new(Vec::new()),
        tx,
        rx: RefCell::new(rx),
        handler: RefCell::new(None),
    });

    // Initial texts.
    apply_language(&state, lang);
    refresh_status(&state, true);
    core::log_line(&format!(
        "GUI started. Game path: {}; DLL: {}; language: {}.",
        initial_path,
        core::resolve_dll_path(&paths, &config).display(),
        lang.code()
    ));

    let event_state = Rc::clone(&state);
    let handler = nwg::full_bind_event_handler(&state.window.handle, move |event, data, handle| {
        handle_event(&event_state, event, data, handle)
    });
    *state.handler.borrow_mut() = Some(handler);

    nwg::dispatch_thread_events();

    if let Some(handler) = state.handler.borrow_mut().take() {
        nwg::unbind_event_handler(&handler);
    }
    Ok(())
}
