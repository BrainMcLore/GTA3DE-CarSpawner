//! In-game vehicle menu: a custom-drawn Dear ImGui overlay rendered through `hudhook`.
//!
//! Design goals:
//!  - two-panel layout: thumbnail list on the left, large preview + Spawn button on the right;
//!  - thumbnails are cells of the embedded 8x7 atlas (`assets/vehicles_atlas.png`);
//!  - keyboard (Win32 GetAsyncKeyState polling) and mouse (absolute cursor + LMB edge detection);
//!  - while open, keyboard/mouse/raw input is blocked from reaching the game;
//!  - no Escape handling (the game itself reacts to Escape), Backspace closes the menu.

#![allow(clippy::too_many_arguments)]

use crate::{
    config_path, game_window_foreground, language, NoteKind, LAST_VEHICLE_ID, NOTES, OPEN_KEY,
    QUICK_KEY, SPAWN_QUEUE,
};
use car_spawner_core::atlas;
use car_spawner_core::config;
use car_spawner_core::keys::{
    key_name, VK_BACK, VK_DOWN, VK_END, VK_HOME, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT,
    VK_UP,
};
use car_spawner_core::lang::Language;
use car_spawner_core::strings::{dll_strings, DllStrings};
use car_spawner_core::vehicles::{
    find_by_id, Category, Vehicle, CATEGORIES, CATEGORY_COUNT, VEHICLES,
};
use hudhook::imgui::{
    sys, Context, FontConfig, FontGlyphRanges, FontId, FontSource, TextureId, Ui,
};
use hudhook::{BeforeWndProc, ImguiRenderLoop, MessageFilter, RenderContext};
use std::ffi::c_void;
use std::path::Path;
use std::ptr;
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use std::time::Instant;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::Input::{
    GetRawInputData, HRAWINPUT, MOUSE_MOVE_ABSOLUTE, RAWINPUT, RAWINPUTHEADER,
    RID_DEVICE_INFO_TYPE, RID_INPUT, RIM_TYPEMOUSE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ClipCursor, GetClientRect, GetCursorPos, GetForegroundWindow, ShowCursor,
    RI_MOUSE_LEFT_BUTTON_DOWN, RI_MOUSE_LEFT_BUTTON_UP, WM_INPUT,
};

const VK_LBUTTON: u16 = 0x01;

// ---------------------------------------------------------------------------
// Fonts and glyph ranges
// ---------------------------------------------------------------------------

/// Latin + Cyrillic + punctuation (— • … « ») + arrows (← ↑ → ↓).
const GLYPH_RANGES: &[u32] = &[
    0x0020, 0x00FF, 0x0400, 0x052F, 0x2000, 0x206F, 0x2190, 0x2193, 0x25A0, 0x25FF, 0,
];

const FONT_BAKE_SIZE: f32 = 48.0;
const ROUND_ALL: sys::ImDrawFlags = sys::ImDrawFlags_RoundCornersAll as sys::ImDrawFlags;
const ROUND_NONE: sys::ImDrawFlags = sys::ImDrawFlags_RoundCornersNone as sys::ImDrawFlags;
const ROUND_TL: sys::ImDrawFlags = sys::ImDrawFlags_RoundCornersTopLeft as sys::ImDrawFlags;
const ROUND_TR: sys::ImDrawFlags = sys::ImDrawFlags_RoundCornersTopRight as sys::ImDrawFlags;
const ROUND_BL: sys::ImDrawFlags = sys::ImDrawFlags_RoundCornersBottomLeft as sys::ImDrawFlags;
const ROUND_BR: sys::ImDrawFlags = sys::ImDrawFlags_RoundCornersBottomRight as sys::ImDrawFlags;

#[derive(Clone, Copy, Default)]
struct FontSet {
    regular: Option<usize>,
    bold: Option<usize>,
    black: Option<usize>,
}

fn encode_font(id: FontId) -> usize {
    unsafe { std::mem::transmute::<FontId, usize>(id) }
}

fn load_system_font(ctx: &mut Context, file: &str) -> Option<usize> {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_string());
    let path = Path::new(&windir).join("Fonts").join(file);
    let data = std::fs::read(&path).ok()?;
    let config = FontConfig {
        size_pixels: FONT_BAKE_SIZE,
        glyph_ranges: FontGlyphRanges::from_slice(GLYPH_RANGES),
        ..Default::default()
    };
    let id = ctx.fonts().add_font(&[FontSource::TtfData {
        data: &data,
        size_pixels: FONT_BAKE_SIZE,
        config: Some(config),
    }]);
    Some(encode_font(id))
}

#[derive(Clone, Copy)]
struct FontPtrs {
    regular: *const sys::ImFont,
    bold: *const sys::ImFont,
    black: *const sys::ImFont,
}

impl FontSet {
    fn resolve(&self, ui: &Ui) -> FontPtrs {
        let fallback = || ui.current_font() as *const _ as *const sys::ImFont;
        let get = |id: Option<usize>| -> *const sys::ImFont {
            let Some(value) = id else {
                return fallback();
            };
            let fid: FontId = unsafe { std::mem::transmute::<usize, FontId>(value) };
            match ui.fonts().get_font(fid) {
                Some(font) => font as *const _ as *const sys::ImFont,
                None => fallback(),
            }
        };
        FontPtrs {
            regular: get(self.regular),
            bold: get(self.bold),
            black: get(self.black),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FontKind {
    Regular,
    Bold,
    Black,
}

// ---------------------------------------------------------------------------
// Colours
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Rgb(u8, u8, u8);

const BLACK: Rgb = Rgb(0, 0, 0);
const ACCENT: Rgb = Rgb(245, 197, 24);
const ACCENT_HI: Rgb = Rgb(255, 216, 74);
const TEXT: Rgb = Rgb(242, 244, 246);
const TEXT_DIM: Rgb = Rgb(158, 170, 182);
const TEXT_MUTED: Rgb = Rgb(108, 120, 132);
const PANEL_BG: Rgb = Rgb(16, 20, 24);
const ROW_BG: Rgb = Rgb(25, 31, 37);
const ROW_ALT: Rgb = Rgb(21, 26, 31);
const ROW_HOVER: Rgb = Rgb(40, 50, 60);
const TAB_BG: Rgb = Rgb(22, 28, 34);
const TAB_BORDER: Rgb = Rgb(58, 70, 82);
const THUMB_BG: Rgb = Rgb(13, 17, 21);
const RED: Rgb = Rgb(255, 107, 107);
const BLUE: Rgb = Rgb(99, 179, 237);

#[inline]
fn v2(x: f32, y: f32) -> sys::ImVec2 {
    sys::ImVec2 { x, y }
}

// ---------------------------------------------------------------------------
// Raw draw-list canvas
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Canvas {
    dl: *mut sys::ImDrawList,
    fonts: FontPtrs,
    alpha: f32,
}

impl Canvas {
    fn c(&self, rgb: Rgb, a: u8) -> u32 {
        let alpha = ((a as f32) * self.alpha).round().clamp(0.0, 255.0) as u32;
        (alpha << 24) | ((rgb.2 as u32) << 16) | ((rgb.1 as u32) << 8) | (rgb.0 as u32)
    }

    fn font(&self, kind: FontKind) -> *const sys::ImFont {
        match kind {
            FontKind::Regular => self.fonts.regular,
            FontKind::Bold => self.fonts.bold,
            FontKind::Black => self.fonts.black,
        }
    }

    fn rect(&self, x1: f32, y1: f32, x2: f32, y2: f32, rgb: Rgb, a: u8, rounding: f32) {
        if x2 <= x1 || y2 <= y1 {
            return;
        }
        unsafe {
            sys::ImDrawList_AddRectFilled(
                self.dl,
                v2(x1, y1),
                v2(x2, y2),
                self.c(rgb, a),
                rounding,
                ROUND_ALL,
            );
        }
    }

    fn rect_outline(
        &self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        rgb: Rgb,
        a: u8,
        rounding: f32,
        thickness: f32,
    ) {
        if x2 <= x1 || y2 <= y1 {
            return;
        }
        unsafe {
            sys::ImDrawList_AddRect(
                self.dl,
                v2(x1, y1),
                v2(x2, y2),
                self.c(rgb, a),
                rounding,
                ROUND_ALL,
                thickness,
            );
        }
    }

    fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, rgb: Rgb, a: u8, thickness: f32) {
        unsafe {
            sys::ImDrawList_AddLine(self.dl, v2(x1, y1), v2(x2, y2), self.c(rgb, a), thickness);
        }
    }

    fn circle(&self, cx: f32, cy: f32, radius: f32, rgb: Rgb, a: u8) {
        unsafe {
            sys::ImDrawList_AddCircleFilled(self.dl, v2(cx, cy), radius, self.c(rgb, a), 0);
        }
    }

    fn circle_ring(&self, cx: f32, cy: f32, radius: f32, rgb: Rgb, a: u8, thickness: f32) {
        unsafe {
            sys::ImDrawList_AddCircle(self.dl, v2(cx, cy), radius, self.c(rgb, a), 0, thickness);
        }
    }

    fn poly(&self, points: &[sys::ImVec2], rgb: Rgb, a: u8) {
        unsafe {
            sys::ImDrawList_AddConvexPolyFilled(
                self.dl,
                points.as_ptr(),
                points.len() as i32,
                self.c(rgb, a),
            );
        }
    }

    fn image_flags(
        &self,
        tex: TextureId,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        uv0: [f32; 2],
        uv1: [f32; 2],
        a: u8,
        rounding: f32,
        flags: sys::ImDrawFlags,
    ) {
        let alpha = ((a as f32) * self.alpha).round().clamp(0.0, 255.0) as u32;
        let col = (alpha << 24) | 0x00FF_FFFF;
        unsafe {
            sys::ImDrawList_AddImageRounded(
                self.dl,
                tex.id() as *mut c_void,
                v2(x1, y1),
                v2(x2, y2),
                sys::ImVec2 {
                    x: uv0[0],
                    y: uv0[1],
                },
                sys::ImVec2 {
                    x: uv1[0],
                    y: uv1[1],
                },
                col,
                rounding,
                flags,
            );
        }
    }

    fn measure(&self, kind: FontKind, size: f32, text: &str) -> [f32; 2] {
        let bytes = text.as_bytes();
        let mut out = sys::ImVec2::zero();
        unsafe {
            sys::ImFont_CalcTextSizeA(
                &mut out,
                self.font(kind) as *mut sys::ImFont,
                size,
                f32::MAX,
                0.0,
                bytes.as_ptr() as *const i8,
                bytes.as_ptr().add(bytes.len()) as *const i8,
                ptr::null_mut(),
            );
        }
        [out.x, out.y]
    }

    fn text(&self, kind: FontKind, size: f32, x: f32, y: f32, rgb: Rgb, a: u8, text: &str) {
        let bytes = text.as_bytes();
        if bytes.is_empty() {
            return;
        }
        unsafe {
            sys::ImDrawList_AddText_FontPtr(
                self.dl,
                self.font(kind),
                size,
                v2(x, y),
                self.c(rgb, a),
                bytes.as_ptr() as *const i8,
                bytes.as_ptr().add(bytes.len()) as *const i8,
                0.0,
                ptr::null(),
            );
        }
    }

    /// Draws text horizontally centred at `cx` and vertically centred at `cy`.
    fn text_centered(
        &self,
        kind: FontKind,
        size: f32,
        cx: f32,
        cy: f32,
        rgb: Rgb,
        a: u8,
        text: &str,
    ) {
        let m = self.measure(kind, size, text);
        self.text(kind, size, cx - m[0] * 0.5, cy - m[1] * 0.5, rgb, a, text);
    }

    fn text_right(
        &self,
        kind: FontKind,
        size: f32,
        x_right: f32,
        cy: f32,
        rgb: Rgb,
        a: u8,
        text: &str,
    ) {
        let m = self.measure(kind, size, text);
        self.text(kind, size, x_right - m[0], cy - m[1] * 0.5, rgb, a, text);
    }

    fn text_left_vcenter(
        &self,
        kind: FontKind,
        size: f32,
        x: f32,
        cy: f32,
        rgb: Rgb,
        a: u8,
        text: &str,
    ) -> f32 {
        let m = self.measure(kind, size, text);
        self.text(kind, size, x, cy - m[1] * 0.5, rgb, a, text);
        m[0]
    }

    /// Very simple greedy word wrapper. Returns the y coordinate after the last line.
    #[allow(clippy::too_many_arguments)]
    fn wrap_text(
        &self,
        kind: FontKind,
        size: f32,
        text: &str,
        max_width: f32,
        line_height: f32,
        rgb: Rgb,
        a: u8,
        x: f32,
        y: f32,
    ) -> f32 {
        let mut cy = y;
        for paragraph in text.split('\n') {
            let mut line = String::new();
            for word in paragraph.split_whitespace() {
                let candidate = if line.is_empty() {
                    word.to_string()
                } else {
                    format!("{line} {word}")
                };
                if line.is_empty() || self.measure(kind, size, &candidate)[0] <= max_width {
                    line = candidate;
                } else {
                    self.text(kind, size, x, cy, rgb, a, &line);
                    cy += line_height;
                    line = word.to_string();
                }
            }
            if !line.is_empty() {
                self.text(kind, size, x, cy, rgb, a, &line);
                cy += line_height;
            }
        }
        cy
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum KeycapStyle {
    Footer,
    Primary,
    OnAccent,
}

impl Canvas {
    fn keycap(&self, x: f32, cy: f32, label: &str, s: f32, style: KeycapStyle) -> f32 {
        let (font_size, pad_x, height) = match style {
            KeycapStyle::Footer => (10.5 * s, 8.0 * s, 22.0 * s),
            KeycapStyle::Primary => (12.5 * s, 11.0 * s, 28.0 * s),
            KeycapStyle::OnAccent => (10.5 * s, 8.0 * s, 22.0 * s),
        };
        let tw = self.measure(FontKind::Bold, font_size, label)[0];
        let w = tw + pad_x * 2.0;
        let (bg, bg_a, border, border_a, fg) = match style {
            KeycapStyle::Footer => (Rgb(15, 19, 23), 250, Rgb(64, 77, 90), 255, ACCENT),
            KeycapStyle::Primary => (Rgb(13, 17, 21), 250, Rgb(58, 69, 81), 255, ACCENT),
            KeycapStyle::OnAccent => (Rgb(13, 16, 19), 245, Rgb(13, 16, 19), 255, ACCENT),
        };
        self.rect(
            x,
            cy - height * 0.5,
            x + w,
            cy + height * 0.5,
            bg,
            bg_a,
            6.0 * s,
        );
        self.rect_outline(
            x,
            cy - height * 0.5,
            x + w,
            cy + height * 0.5,
            border,
            border_a,
            6.0 * s,
            1.0 * s,
        );
        self.text_centered(FontKind::Bold, font_size, x + w * 0.5, cy, fg, 245, label);
        w
    }
}

// ---------------------------------------------------------------------------
// Input helpers
// ---------------------------------------------------------------------------

fn key_down(vk: u16) -> bool {
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

fn edge(previous: &mut bool, down: bool) -> bool {
    let hit = down && !*previous;
    *previous = down;
    hit
}

#[derive(Clone, Copy, Default)]
struct HeldKey {
    previous: bool,
    next_repeat: f64,
}

impl HeldKey {
    fn step(&mut self, down: bool, now: f64, first_delay: f64, interval: f64) -> bool {
        let fire = if down && !self.previous {
            self.next_repeat = now + first_delay;
            true
        } else if down && now >= self.next_repeat {
            self.next_repeat = now + interval;
            true
        } else {
            false
        };
        self.previous = down;
        fire
    }

    fn reset(&mut self) {
        self.previous = false;
    }
}

fn point_in(px: f32, py: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> bool {
    px >= x1 && px <= x2 && py >= y1 && py <= y2
}

fn hide_os_cursor() -> u32 {
    let mut calls = 0u32;
    while calls < 16 {
        let count = unsafe { ShowCursor(false) };
        calls += 1;
        if count < 0 {
            break;
        }
    }
    calls
}

fn restore_os_cursor(calls: u32) {
    for _ in 0..calls {
        unsafe {
            ShowCursor(true);
        }
    }
}

// ---------------------------------------------------------------------------
// Atlas decoding
// ---------------------------------------------------------------------------

fn decode_atlas() -> (Vec<u8>, u32, u32) {
    let bytes = include_bytes!("../assets/vehicles_atlas.png");
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let Ok(mut reader) = decoder.read_info() else {
        return (
            vec![0; (atlas::ATLAS_W * atlas::ATLAS_H * 4) as usize],
            atlas::ATLAS_W,
            atlas::ATLAS_H,
        );
    };
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let Ok(info) = reader.next_frame(&mut buf) else {
        return (
            vec![0; (atlas::ATLAS_W * atlas::ATLAS_H * 4) as usize],
            atlas::ATLAS_W,
            atlas::ATLAS_H,
        );
    };
    let raw = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity(raw.len() / 3 * 4);
            for px in raw.chunks_exact(3) {
                out.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
            out
        }
        _ => {
            return (
                vec![0; (atlas::ATLAS_W * atlas::ATLAS_H * 4) as usize],
                atlas::ATLAS_W,
                atlas::ATLAS_H,
            )
        }
    };
    (rgba, info.width, info.height)
}

// ---------------------------------------------------------------------------
// Layout and state
// ---------------------------------------------------------------------------

const VISIBLE_ROWS: usize = 7;

#[derive(Clone, Copy)]
struct Layout {
    s: f32,
    ox: f32,
    oy: f32,
    w: f32,
    h: f32,
    tabs_y: f32,
    tab_h: f32,
    tab_w: f32,
    tab_gap: f32,
    list_x: f32,
    list_y: f32,
    list_w: f32,
    view_h: f32,
    row_h: f32,
    row_step: f32,
    prev_x: f32,
    prev_y: f32,
    prev_w: f32,
    prev_h: f32,
    title_y: f32,
    meta_y: f32,
    desc_y: f32,
    button_y: f32,
    button_h: f32,
    footer_line_y: f32,
    footer_cy: f32,
}

impl Layout {
    fn new(display: [f32; 2], s: f32, slide: f32) -> Self {
        let w = 1260.0 * s;
        let h = 800.0 * s;
        let ox = ((display[0] - w) * 0.5).floor();
        let oy = ((display[1] - h) * 0.5).floor() + slide;
        let pad = 28.0 * s;
        let tabs_y = oy + 104.0 * s;
        let tab_h = 62.0 * s;
        let tab_gap = 10.0 * s;
        let tab_w = (w - 2.0 * pad - 4.0 * tab_gap) / 5.0;
        let content_y = oy + 182.0 * s;
        let list_x = ox + pad;
        let list_y = content_y + 6.0 * s;
        let list_w = 640.0 * s;
        let row_h = 74.0 * s;
        let row_step = 78.0 * s;
        let view_h = (VISIBLE_ROWS as f32) * row_step - 4.0 * s;
        let prev_x = ox + (28.0 + 640.0 + 24.0) * s;
        let prev_y = content_y;
        let prev_w = 540.0 * s;
        let prev_h = 304.0 * s;
        Self {
            s,
            ox,
            oy,
            w,
            h,
            tabs_y,
            tab_h,
            tab_w,
            tab_gap,
            list_x,
            list_y,
            list_w,
            view_h,
            row_h,
            row_step,
            prev_x,
            prev_y,
            prev_w,
            prev_h,
            title_y: prev_y + prev_h + 16.0 * s,
            meta_y: prev_y + prev_h + 64.0 * s,
            desc_y: prev_y + prev_h + 92.0 * s,
            button_y: oy + 682.0 * s,
            button_h: 54.0 * s,
            footer_line_y: oy + 748.0 * s,
            footer_cy: oy + 774.0 * s,
        }
    }

    /// Content-space rectangle of tab `index` (screen pixels, no slide offset).
    fn tab_rect(&self, index: usize, slide: f32) -> (f32, f32, f32, f32) {
        let x1 = self.ox + 28.0 * self.s + index as f32 * (self.tab_w + self.tab_gap);
        let y1 = self.tabs_y - slide;
        (x1, y1, x1 + self.tab_w, y1 + self.tab_h)
    }

    fn button_rect(&self) -> (f32, f32, f32, f32) {
        (
            self.prev_x,
            self.button_y,
            self.prev_x + self.prev_w,
            self.button_y + self.button_h,
        )
    }

    fn list_clip(&self) -> (f32, f32, f32, f32) {
        (
            self.list_x - 2.0 * self.s,
            self.list_y - 4.0 * self.s,
            self.list_x + self.list_w + 2.0 * self.s,
            self.list_y + self.view_h + 4.0 * self.s,
        )
    }
}

#[derive(Clone, Copy, Default)]
struct Hover {
    tab: Option<usize>,
    row: Option<usize>,
    button: bool,
}

/// Relative mouse movement collected from `WM_INPUT` messages on the render thread.
///
/// The game captures and re-centres the hardware cursor every frame, so absolute `GetCursorPos`
/// coordinates cannot be used for clicking the menu. Raw deltas drive a virtual cursor instead.
#[derive(Default)]
struct RawMouseState {
    dx: f32,
    dy: f32,
    lmb_down: bool,
    pending: bool,
    seen: bool,
}

pub struct Overlay {
    frame: u64,
    start: Instant,
    last_frame: Instant,
    open: bool,
    open_t: f32,
    first_open_logged: bool,

    fonts: FontSet,
    tex: Option<TextureId>,
    atlas: Vec<u8>,
    atlas_w: u32,
    atlas_h: u32,

    lang: Language,
    category: usize,
    selected: usize,
    scroll: f32,
    scroll_target: f32,
    rng: u64,

    mouse: [f32; 2],
    mouse_inside: bool,
    focused: bool,
    prev_open_down: bool,
    prev_lmb: bool,
    prev_enter: bool,
    prev_back: bool,
    prev_pgup: bool,
    prev_pgdn: bool,
    prev_home: bool,
    prev_end: bool,
    rep_up: HeldKey,
    rep_down: HeldKey,
    rep_left: HeldKey,
    rep_right: HeldKey,
    cursor_hidden_calls: u32,

    raw_mouse: Mutex<RawMouseState>,
    vmouse: [f32; 2],
    vmouse_init: bool,
}

impl Overlay {
    pub fn new() -> Self {
        let (atlas, atlas_w, atlas_h) = decode_atlas();
        let lang = language();
        let last_id = LAST_VEHICLE_ID.load(Ordering::Relaxed);
        let (atlas_index, vehicle) = find_by_id(last_id).unwrap_or((0, &VEHICLES[0]));
        let category = vehicle.category.index();
        let selected = atlas_index - vehicle.category.start_index() + 1;
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15)
            | 1;
        let now = Instant::now();
        Self {
            frame: 0,
            start: now,
            last_frame: now,
            open: false,
            open_t: 0.0,
            first_open_logged: false,
            fonts: FontSet::default(),
            tex: None,
            atlas,
            atlas_w,
            atlas_h,
            lang,
            category,
            selected,
            scroll: 0.0,
            scroll_target: 0.0,
            rng: seed,
            mouse: [0.0, 0.0],
            mouse_inside: false,
            focused: false,
            prev_open_down: false,
            prev_lmb: false,
            prev_enter: false,
            prev_back: false,
            prev_pgup: false,
            prev_pgdn: false,
            prev_home: false,
            prev_end: false,
            rep_up: HeldKey::default(),
            rep_down: HeldKey::default(),
            rep_left: HeldKey::default(),
            rep_right: HeldKey::default(),
            cursor_hidden_calls: 0,
            raw_mouse: Mutex::new(RawMouseState::default()),
            vmouse: [0.0, 0.0],
            vmouse_init: false,
        }
    }

    fn reset_raw_mouse(&self) {
        let mut raw = self.raw_mouse.lock().unwrap_or_else(|e| e.into_inner());
        raw.dx = 0.0;
        raw.dy = 0.0;
        raw.lmb_down = false;
        raw.pending = false;
    }

    fn take_raw_mouse(&self) -> (f32, f32, bool, bool) {
        let mut raw = self.raw_mouse.lock().unwrap_or_else(|e| e.into_inner());
        let dx = raw.dx;
        let dy = raw.dy;
        raw.dx = 0.0;
        raw.dy = 0.0;
        let lmb = raw.lmb_down;
        let pending = raw.pending;
        raw.pending = false;
        (dx, dy, lmb, pending)
    }

    fn strings(&self) -> &'static DllStrings {
        dll_strings(self.lang)
    }

    fn category_obj(&self) -> Category {
        CATEGORIES
            .get(self.category)
            .copied()
            .unwrap_or(Category::Cars)
    }

    fn total_items(&self) -> usize {
        1 + self.category_obj().vehicles().len()
    }

    fn selected_vehicle(&self) -> Option<&'static Vehicle> {
        if self.selected == 0 {
            None
        } else {
            self.category_obj().vehicles().get(self.selected - 1)
        }
    }

    fn next_rand(&mut self) -> u64 {
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn max_scroll(&self) -> f32 {
        (self.total_items().saturating_sub(VISIBLE_ROWS)) as f32
    }

    fn ensure_visible(&mut self) {
        let sel = self.selected as f32;
        if sel < self.scroll_target {
            self.scroll_target = sel;
        } else if sel >= self.scroll_target + VISIBLE_ROWS as f32 {
            self.scroll_target = sel + 1.0 - VISIBLE_ROWS as f32;
        }
        self.scroll_target = self.scroll_target.clamp(0.0, self.max_scroll());
    }

    fn snap_scroll(&mut self) {
        let sel = self.selected as f32;
        let mut target = self.scroll_target;
        if sel < target {
            target = sel;
        } else if sel >= target + VISIBLE_ROWS as f32 {
            target = sel + 1.0 - VISIBLE_ROWS as f32;
        }
        self.scroll_target = target.clamp(0.0, self.max_scroll());
        self.scroll = self.scroll_target;
    }

    fn move_selection(&mut self, delta: i32) {
        let total = self.total_items() as i64;
        if total <= 0 {
            return;
        }
        let next = (self.selected as i64 + delta as i64).rem_euclid(total);
        self.selected = next as usize;
        self.ensure_visible();
    }

    fn set_category(&mut self, category: usize) {
        if category >= CATEGORY_COUNT || category == self.category {
            return;
        }
        self.category = category;
        self.selected = 1; // first vehicle of the new category
        self.scroll = 0.0;
        self.scroll_target = 0.0;
    }

    fn open_menu(&mut self) {
        self.open = true;
        self.open_t = 0.0;
        self.ensure_visible();
        self.snap_scroll();
        self.vmouse_init = false;
        self.reset_raw_mouse();
        self.cursor_hidden_calls = hide_os_cursor();
        unsafe {
            let _ = ClipCursor(None);
        }
    }

    fn close_menu(&mut self) {
        if !self.open {
            return;
        }
        self.open = false;
        self.open_t = 0.0;
        unsafe {
            let _ = ClipCursor(None);
        }
        if self.cursor_hidden_calls > 0 {
            restore_os_cursor(self.cursor_hidden_calls);
            self.cursor_hidden_calls = 0;
        }
        self.vmouse_init = false;
        self.reset_raw_mouse();
        self.rep_up.reset();
        self.rep_down.reset();
        self.rep_left.reset();
        self.rep_right.reset();
        self.prev_lmb = false;
        self.prev_enter = false;
        self.prev_back = false;
        self.prev_pgup = false;
        self.prev_pgdn = false;
        self.prev_home = false;
        self.prev_end = false;
    }

    fn queue_vehicle(&mut self, vehicle: &'static Vehicle) {
        LAST_VEHICLE_ID.store(vehicle.id, Ordering::Relaxed);
        SPAWN_QUEUE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push_back(vehicle.id);
        if let Some(path) = config_path() {
            let _ = config::ini_set(path, "Last", "VehicleId", &vehicle.id.to_string());
        }
        crate::logline!("Queued spawn: {} (ID {}).", vehicle.name, vehicle.id);
    }

    fn spawn_selected(&mut self) {
        if self.selected == 0 {
            let index = (self.next_rand() % VEHICLES.len() as u64) as usize;
            self.queue_vehicle(&VEHICLES[index]);
        } else if let Some(vehicle) = self.selected_vehicle() {
            self.queue_vehicle(vehicle);
        }
    }

    // -----------------------------------------------------------------------
    // Per-frame input state
    // -----------------------------------------------------------------------

    /// Updates `self.mouse` / `self.mouse_inside`; returns whether the cursor is inside the game's client area.
    fn update_mouse(&mut self, display: [f32; 2]) -> bool {
        let mut inside = false;
        let mut mouse = [0.0f32; 2];
        let fg = unsafe { GetForegroundWindow() };
        if !fg.0.is_null() {
            let mut rc = RECT::default();
            if unsafe { GetClientRect(fg, &mut rc) }.is_ok() && rc.right > 0 && rc.bottom > 0 {
                let mut pt = POINT::default();
                if unsafe { GetCursorPos(&mut pt) }.is_ok() {
                    let _ = unsafe { ScreenToClient(fg, &mut pt) };
                    let sx = display[0] / rc.right as f32;
                    let sy = display[1] / rc.bottom as f32;
                    mouse = [pt.x as f32 * sx, pt.y as f32 * sy];
                    inside = pt.x >= 0 && pt.y >= 0 && pt.x < rc.right && pt.y < rc.bottom;
                }
            }
        }
        self.mouse = mouse;
        self.mouse_inside = inside;
        inside
    }

    fn draw_notes(&self, ui: &Ui, display: [f32; 2], s: f32) {
        #[derive(Clone)]
        struct DrawnNote {
            text: String,
            kind: NoteKind,
            alpha: f32,
        }
        let now = Instant::now();
        let mut drawn: Vec<DrawnNote> = Vec::new();
        {
            let mut notes = NOTES.lock().unwrap_or_else(|e| e.into_inner());
            notes.retain(|n| n.expires > now);
            for note in notes.iter().rev().take(4) {
                let total = note
                    .expires
                    .saturating_duration_since(note.created)
                    .as_secs_f32()
                    .max(0.01);
                let remaining = note.expires.saturating_duration_since(now).as_secs_f32();
                let elapsed = now.saturating_duration_since(note.created).as_secs_f32();
                let appear = (elapsed / 0.14).clamp(0.0, 1.0);
                let disappear = (remaining / 0.35).clamp(0.0, 1.0);
                let _ = total;
                drawn.push(DrawnNote {
                    text: note.text.clone(),
                    kind: note.kind,
                    alpha: appear * disappear,
                });
            }
        }
        if drawn.is_empty() {
            return;
        }
        let fonts = self.fonts.resolve(ui);
        let dl = unsafe { sys::igGetForegroundDrawList() };
        let canvas = Canvas {
            dl,
            fonts,
            alpha: 1.0,
        };
        let mut bottom = display[1] - 26.0 * s;
        let right = display[0] - 26.0 * s;
        for note in &drawn {
            let text_size = 15.0 * s;
            let m = canvas.measure(FontKind::Bold, text_size, &note.text);
            let w = m[0] + 38.0 * s;
            let h = 42.0 * s;
            let x1 = right - w;
            let y1 = bottom - h;
            let fade = note.alpha.max(0.0);
            let accent = match note.kind {
                NoteKind::Info => BLUE,
                NoteKind::Success => ACCENT,
                NoteKind::Error => RED,
            };
            let bg_a = (236.0 * fade) as u8;
            let bar_a = (255.0 * fade) as u8;
            let text_a = (248.0 * fade) as u8;
            canvas.rect(x1, y1, right, bottom, Rgb(14, 18, 23), bg_a, 10.0 * s);
            canvas.rect_outline(
                x1,
                y1,
                right,
                bottom,
                Rgb(255, 255, 255),
                (22.0 * fade) as u8,
                10.0 * s,
                1.0 * s,
            );
            // left accent bar
            canvas.rect(
                x1 + 3.0 * s,
                y1 + 7.0 * s,
                x1 + 6.8 * s,
                bottom - 7.0 * s,
                accent,
                bar_a,
                2.0 * s,
            );
            canvas.text_left_vcenter(
                FontKind::Bold,
                text_size,
                x1 + 20.0 * s,
                y1 + h * 0.5,
                TEXT,
                text_a,
                &note.text,
            );
            bottom = y1 - 8.0 * s;
        }
    }

    fn draw_cursor(&self, canvas: &Canvas, s: f32) {
        let [mx, my] = self.mouse;
        let k = 1.25 * s;
        // Arrow pointer, classic shape; drawn with a black outline and yellow fill.
        let pts: [(f32, f32); 7] = [
            (0.0, 0.0),
            (0.0, 20.0),
            (4.8, 15.4),
            (8.2, 22.8),
            (11.4, 21.3),
            (8.0, 14.2),
            (14.2, 14.2),
        ];
        let outline: Vec<sys::ImVec2> = pts
            .iter()
            .map(|(x, y)| {
                let px = x * k * 1.18 + 2.0 * s;
                let py = y * k * 1.18 + 2.0 * s;
                v2(mx - 1.0 * s + px, my - 1.0 * s + py)
            })
            .collect();
        let fill: Vec<sys::ImVec2> = pts
            .iter()
            .map(|(x, y)| v2(mx + x * k, my + y * k))
            .collect();
        canvas.poly(&outline, BLACK, 235);
        canvas.poly(&fill, ACCENT_HI, 255);
    }

    // -----------------------------------------------------------------------
    // Panel drawing
    // -----------------------------------------------------------------------

    fn tab_label(&self, strings: &DllStrings, index: usize) -> &'static str {
        match index {
            0 => strings.tab_cars,
            1 => strings.tab_emergency,
            2 => strings.tab_vans,
            3 => strings.tab_dodo,
            _ => strings.tab_boats,
        }
    }

    fn category_label(&self, strings: &DllStrings, category: Category) -> &'static str {
        match category {
            Category::Cars => strings.tab_cars,
            Category::Emergency => strings.tab_emergency,
            Category::Vans => strings.tab_vans,
            Category::Dodo => strings.tab_dodo,
            Category::Boats => strings.tab_boats,
        }
    }

    fn draw_panel(
        &self,
        canvas: &Canvas,
        lay: &Layout,
        hover: &Hover,
        display: [f32; 2],
        slide: f32,
    ) {
        let s = lay.s;
        let strings = self.strings();
        let cat = self.category_obj();
        let cat_vehicles = cat.vehicles();
        let total_items = self.total_items();
        let selected_vehicle = self.selected_vehicle();
        let selected_index = self.selected;

        // Full-screen dim.
        canvas.rect(0.0, 0.0, display[0], display[1], BLACK, 92, 0.0);

        // Drop shadow + panel body.
        canvas.rect(
            lay.ox - 10.0 * s,
            lay.oy - 4.0 * s,
            lay.ox + lay.w + 10.0 * s,
            lay.oy + lay.h + 12.0 * s,
            BLACK,
            38,
            28.0 * s,
        );
        canvas.rect(
            lay.ox - 4.0 * s,
            lay.oy,
            lay.ox + lay.w + 4.0 * s,
            lay.oy + lay.h + 5.0 * s,
            BLACK,
            55,
            24.0 * s,
        );
        canvas.rect(
            lay.ox,
            lay.oy,
            lay.ox + lay.w,
            lay.oy + lay.h,
            PANEL_BG,
            250,
            22.0 * s,
        );
        canvas.rect_outline(
            lay.ox,
            lay.oy,
            lay.ox + lay.w,
            lay.oy + lay.h,
            Rgb(255, 255, 255),
            24,
            22.0 * s,
            1.0 * s,
        );
        // thin accent glow line at the very top
        canvas.rect(
            lay.ox + 26.0 * s,
            lay.oy,
            lay.ox + 190.0 * s,
            lay.oy + 3.0 * s,
            ACCENT,
            230,
            2.0 * s,
        );

        // ---------------- Header ----------------
        let pad = 28.0 * s;
        canvas.rect(
            lay.ox + pad,
            lay.oy + 26.0 * s,
            lay.ox + pad + 5.0 * s,
            lay.oy + 68.0 * s,
            ACCENT,
            255,
            2.5 * s,
        );
        canvas.text(
            FontKind::Black,
            38.0 * s,
            lay.ox + pad + 16.0 * s,
            lay.oy + 20.0 * s,
            ACCENT,
            255,
            strings.title,
        );
        canvas.text(
            FontKind::Bold,
            12.5 * s,
            lay.ox + pad + 18.0 * s,
            lay.oy + 67.0 * s,
            TEXT_DIM,
            230,
            strings.subtitle,
        );

        // Language badge and total vehicle count (top right).
        let lang_text = if self.lang == Language::Ru {
            "RU"
        } else {
            "EN"
        };
        let lang_w = 42.0 * s;
        let lang_x = lay.ox + lay.w - pad - lang_w;
        let lang_y = lay.oy + 25.0 * s;
        canvas.rect(
            lang_x,
            lang_y,
            lang_x + lang_w,
            lang_y + 26.0 * s,
            Rgb(23, 29, 35),
            245,
            8.0 * s,
        );
        canvas.rect_outline(
            lang_x,
            lang_y,
            lang_x + lang_w,
            lang_y + 26.0 * s,
            ACCENT,
            120,
            8.0 * s,
            1.0 * s,
        );
        canvas.text_centered(
            FontKind::Bold,
            12.0 * s,
            lang_x + lang_w * 0.5,
            lang_y + 13.0 * s,
            ACCENT,
            245,
            lang_text,
        );

        let count_text = strings
            .footer_count
            .replace("{n}", &VEHICLES.len().to_string());
        canvas.text_right(
            FontKind::Regular,
            13.5 * s,
            lang_x - 14.0 * s,
            lang_y + 13.0 * s,
            TEXT_DIM,
            225,
            &count_text,
        );

        // Header divider.
        let header_line_y = lay.oy + 98.0 * s;
        canvas.line(
            lay.ox + pad,
            header_line_y,
            lay.ox + lay.w - pad,
            header_line_y,
            Rgb(255, 255, 255),
            18,
            1.0 * s,
        );

        // ---------------- Category tabs ----------------
        for (i, &cat_i) in CATEGORIES.iter().enumerate() {
            let (x1, y1, x2, y2) = lay.tab_rect(i, slide);
            let active = i == self.category;
            let hovered = hover.tab == Some(i);
            let count = cat_i.vehicles().len().to_string();
            if active {
                let fill = if hovered { ACCENT_HI } else { ACCENT };
                canvas.rect(x1, y1, x2, y2, fill, 255, 13.0 * s);
                // subtle bottom shade
                canvas.rect(
                    x1 + 12.0 * s,
                    y2 - 4.0 * s,
                    x2 - 12.0 * s,
                    y2 - 1.5 * s,
                    Rgb(150, 110, 0),
                    90,
                    2.0 * s,
                );
            } else {
                let fill = if hovered { ROW_HOVER } else { TAB_BG };
                let border = if hovered { ACCENT } else { TAB_BORDER };
                canvas.rect(x1, y1, x2, y2, fill, 245, 13.0 * s);
                canvas.rect_outline(
                    x1,
                    y1,
                    x2,
                    y2,
                    border,
                    if hovered { 150 } else { 190 },
                    13.0 * s,
                    1.0 * s,
                );
            }
            let label = self.tab_label(strings, i);
            let max_w = lay.tab_w - 18.0 * s;
            let mut font_size = 16.5 * s;
            let tw = canvas.measure(FontKind::Bold, font_size, label)[0];
            if tw > max_w {
                font_size *= max_w / tw;
            }
            let cx = (x1 + x2) * 0.5;
            if active {
                canvas.text_centered(
                    FontKind::Bold,
                    font_size,
                    cx,
                    y1 + 22.0 * s,
                    Rgb(12, 14, 16),
                    255,
                    label,
                );
                canvas.text_centered(
                    FontKind::Bold,
                    11.5 * s,
                    cx,
                    y1 + 43.0 * s,
                    Rgb(12, 14, 16),
                    175,
                    &count,
                );
            } else {
                canvas.text_centered(
                    FontKind::Bold,
                    font_size,
                    cx,
                    y1 + 22.0 * s,
                    TEXT,
                    if hovered { 255 } else { 232 },
                    label,
                );
                canvas.text_centered(
                    FontKind::Bold,
                    11.5 * s,
                    cx,
                    y1 + 43.0 * s,
                    TEXT_DIM,
                    210,
                    &count,
                );
            }
        }

        // ---------------- Vehicle list ----------------
        let (cx1, cy1, cx2, cy2) = lay.list_clip();
        // backdrop frame
        canvas.rect(
            lay.list_x - 5.0 * s,
            lay.list_y - 5.0 * s,
            lay.list_x + lay.list_w + 5.0 * s,
            lay.list_y + lay.view_h + 5.0 * s,
            Rgb(8, 11, 14),
            170,
            17.0 * s,
        );
        canvas.rect_outline(
            lay.list_x - 5.0 * s,
            lay.list_y - 5.0 * s,
            lay.list_x + lay.list_w + 5.0 * s,
            lay.list_y + lay.view_h + 5.0 * s,
            Rgb(255, 255, 255),
            16,
            17.0 * s,
            1.0 * s,
        );

        unsafe {
            sys::ImDrawList_PushClipRect(canvas.dl, v2(cx1, cy1), v2(cx2, cy2), true);
        }
        let first = (self.scroll.floor() as isize).max(0) as usize;
        let last = ((self.scroll + VISIBLE_ROWS as f32).ceil() as usize + 1).min(total_items);
        for i in first..last {
            let y = lay.list_y + (i as f32 - self.scroll) * lay.row_step;
            if y + lay.row_h < lay.list_y - 2.0 * s || y > lay.list_y + lay.view_h + 2.0 * s {
                continue;
            }
            let selected = i == selected_index;
            let hovered = hover.row == Some(i) && !selected;
            let rx1 = lay.list_x;
            let rx2 = lay.list_x + lay.list_w;
            let (row_bg, row_a) = if selected {
                (ACCENT, 255)
            } else if hovered {
                (ROW_HOVER, 252)
            } else if i % 2 == 0 {
                (ROW_BG, 245)
            } else {
                (ROW_ALT, 245)
            };
            canvas.rect(rx1, y, rx2, y + lay.row_h, row_bg, row_a, 13.0 * s);
            if !selected {
                canvas.rect_outline(
                    rx1,
                    y,
                    rx2,
                    y + lay.row_h,
                    Rgb(255, 255, 255),
                    if hovered { 34 } else { 12 },
                    13.0 * s,
                    1.0 * s,
                );
            }

            // Thumbnail (100 x 56.25, vertically centred in the 74 px row).
            let tx1 = rx1 + 9.0 * s;
            let tw = 100.0 * s;
            let th = tw * 9.0 / 16.0;
            let ty1 = y + (lay.row_h - th) * 0.5;
            let tx2 = tx1 + tw;
            let ty2 = ty1 + th;
            let tile_bg = if selected { Rgb(15, 18, 22) } else { THUMB_BG };
            canvas.rect(tx1, ty1, tx2, ty2, tile_bg, 255, 9.0 * s);
            if i == 0 {
                canvas.rect_outline(tx1, ty1, tx2, ty2, ACCENT, 135, 9.0 * s, 1.0 * s);
                canvas.text_centered(
                    FontKind::Black,
                    27.0 * s,
                    (tx1 + tx2) * 0.5,
                    (ty1 + ty2) * 0.5 - 1.0 * s,
                    ACCENT,
                    255,
                    "?",
                );
                // small decorative dots
                canvas.circle(tx1 + 13.0 * s, ty1 + 12.0 * s, 2.2 * s, ACCENT, 210);
                canvas.circle(tx2 - 13.0 * s, ty2 - 12.0 * s, 2.2 * s, ACCENT, 210);
            } else if let Some(tex) = self.tex {
                let atlas_index = cat.start_index() + (i - 1);
                let (uv0, uv1) = atlas::cell_uv(atlas_index);
                canvas.image_flags(tex, tx1, ty1, tx2, ty2, uv0, uv1, 255, 9.0 * s, ROUND_ALL);
                canvas.rect_outline(tx1, ty1, tx2, ty2, BLACK, 70, 9.0 * s, 1.0 * s);
            }

            let title_x = rx1 + 122.0 * s;
            let (title, meta): (&str, String) = if i == 0 {
                (strings.random_title, strings.random_meta.to_string())
            } else {
                let v = &cat_vehicles[i - 1];
                (v.name, format!("{} {}", strings.id_label, v.id))
            };
            let title_col = if selected { Rgb(12, 14, 16) } else { TEXT };
            let meta_col = if selected { Rgb(12, 14, 16) } else { TEXT_DIM };
            let meta_a = if selected { 175 } else { 230 };
            canvas.text(
                FontKind::Bold,
                22.0 * s,
                title_x,
                y + 12.0 * s,
                title_col,
                255,
                title,
            );
            canvas.text(
                FontKind::Bold,
                13.0 * s,
                title_x,
                y + 42.0 * s,
                meta_col,
                meta_a,
                &meta,
            );

            if selected {
                let cap_w =
                    canvas.measure(FontKind::Bold, 10.5 * s, strings.key_enter)[0] + 16.0 * s;
                let cap_x = rx2 - 12.0 * s - cap_w;
                canvas.keycap(
                    cap_x,
                    y + lay.row_h * 0.5,
                    strings.key_enter,
                    s,
                    KeycapStyle::OnAccent,
                );
            }
        }
        unsafe {
            sys::ImDrawList_PopClipRect(canvas.dl);
        }

        // Scrollbar.
        let max_scroll = self.max_scroll();
        if max_scroll > 0.0 {
            let track_x = lay.list_x + lay.list_w + 10.0 * s;
            let track_w = 4.0 * s;
            let track_y1 = lay.list_y;
            let track_y2 = lay.list_y + lay.view_h;
            canvas.rect(
                track_x,
                track_y1,
                track_x + track_w,
                track_y2,
                Rgb(255, 255, 255),
                24,
                2.0 * s,
            );
            let frac = VISIBLE_ROWS as f32 / total_items as f32;
            let thumb_h = (lay.view_h * frac).max(30.0 * s);
            let thumb_y = track_y1 + (self.scroll / max_scroll) * (lay.view_h - thumb_h);
            canvas.rect(
                track_x,
                thumb_y,
                track_x + track_w,
                thumb_y + thumb_h,
                ACCENT,
                238,
                2.0 * s,
            );
        }

        // ---------------- Preview panel ----------------
        let px1 = lay.prev_x;
        let py1 = lay.prev_y;
        let px2 = px1 + lay.prev_w;
        let py2 = py1 + lay.prev_h;
        canvas.rect(px1, py1, px2, py2, Rgb(8, 11, 14), 255, 17.0 * s);

        let is_random = selected_index == 0;
        if let Some(tex) = self.tex {
            if is_random {
                // 3x3 collage of iconic vehicles + big question mark.
                let collage = [0usize, 5, 20, 22, 29, 32, 40, 50, 55];
                let cell_w = lay.prev_w / 3.0;
                let cell_h = lay.prev_h / 3.0;
                let r = 14.0 * s;
                for (n, atlas_index) in collage.iter().enumerate() {
                    let col = n % 3;
                    let row = n / 3;
                    let x1 = px1 + col as f32 * cell_w;
                    let y1 = py1 + row as f32 * cell_h;
                    let x2 = x1 + cell_w + 0.5;
                    let y2 = y1 + cell_h + 0.5;
                    let flags = match (col, row) {
                        (0, 0) => ROUND_TL,
                        (2, 0) => ROUND_TR,
                        (0, 2) => ROUND_BL,
                        (2, 2) => ROUND_BR,
                        _ => ROUND_NONE,
                    };
                    let (uv0, uv1) = atlas::cell_uv(*atlas_index);
                    canvas.image_flags(tex, x1, y1, x2, y2, uv0, uv1, 255, r, flags);
                }
                canvas.rect(px1, py1, px2, py2, Rgb(6, 9, 13), 130, 17.0 * s);
                let ccx = (px1 + px2) * 0.5;
                let ccy = (py1 + py2) * 0.5;
                canvas.circle(ccx + 2.0 * s, ccy + 4.0 * s, 46.0 * s, BLACK, 110);
                canvas.circle(ccx, ccy, 44.0 * s, ACCENT, 252);
                canvas.circle_ring(ccx, ccy, 38.0 * s, Rgb(12, 14, 16), 60, 2.0 * s);
                canvas.text_centered(
                    FontKind::Black,
                    54.0 * s,
                    ccx,
                    ccy - 2.0 * s,
                    Rgb(12, 14, 16),
                    255,
                    "?",
                );
            } else if let Some(vehicle) = selected_vehicle {
                if let Some((atlas_index, _)) = find_by_id(vehicle.id) {
                    let (uv0, uv1) = atlas::cell_uv(atlas_index);
                    canvas.image_flags(
                        tex,
                        px1 + 2.0 * s,
                        py1 + 2.0 * s,
                        px2 - 2.0 * s,
                        py2 - 2.0 * s,
                        uv0,
                        uv1,
                        255,
                        15.0 * s,
                        ROUND_ALL,
                    );
                }
            }
        }
        canvas.rect_outline(
            px1,
            py1,
            px2,
            py2,
            Rgb(255, 255, 255),
            34,
            17.0 * s,
            1.5 * s,
        );

        // Category / lucky-pick badge (top-left of the preview image).
        let badge_text = if is_random {
            strings.random_badge.to_string()
        } else {
            self.category_label(strings, cat).to_uppercase()
        };
        let badge_font = 11.0 * s;
        let badge_tw = canvas.measure(FontKind::Bold, badge_font, &badge_text)[0];
        let badge_x = px1 + 14.0 * s;
        let badge_y = py1 + 14.0 * s;
        let badge_h = 28.0 * s;
        let badge_w = badge_tw + 35.0 * s;
        canvas.rect(
            badge_x,
            badge_y,
            badge_x + badge_w,
            badge_y + badge_h,
            Rgb(10, 13, 17),
            225,
            8.0 * s,
        );
        canvas.rect_outline(
            badge_x,
            badge_y,
            badge_x + badge_w,
            badge_y + badge_h,
            ACCENT,
            95,
            8.0 * s,
            1.0 * s,
        );
        canvas.circle(
            badge_x + 14.0 * s,
            badge_y + badge_h * 0.5,
            3.2 * s,
            ACCENT,
            255,
        );
        canvas.text_left_vcenter(
            FontKind::Bold,
            badge_font,
            badge_x + 23.0 * s,
            badge_y + badge_h * 0.5,
            TEXT,
            245,
            &badge_text,
        );

        // ID pill (top-right of the image) for real vehicles.
        if let Some(vehicle) = selected_vehicle {
            let id_text = format!("{} {}", strings.id_label, vehicle.id);
            let id_font = 15.0 * s;
            let id_tw = canvas.measure(FontKind::Bold, id_font, &id_text)[0];
            let id_w = id_tw + 24.0 * s;
            let id_h = 30.0 * s;
            let id_x = px2 - 14.0 * s - id_w;
            let id_y = py1 + 14.0 * s;
            canvas.rect(
                id_x,
                id_y,
                id_x + id_w,
                id_y + id_h,
                Rgb(10, 13, 17),
                225,
                8.0 * s,
            );
            canvas.rect_outline(
                id_x,
                id_y,
                id_x + id_w,
                id_y + id_h,
                ACCENT,
                95,
                8.0 * s,
                1.0 * s,
            );
            canvas.text_centered(
                FontKind::Bold,
                id_font,
                id_x + id_w * 0.5,
                id_y + id_h * 0.5,
                ACCENT,
                255,
                &id_text,
            );
        }

        // Title, meta, description.
        let (title, meta_value, desc): (&str, String, String) = if is_random {
            (
                strings.random_title,
                strings.random_meta.to_uppercase(),
                strings.random_desc.to_string(),
            )
        } else {
            let v = selected_vehicle.unwrap_or(&VEHICLES[0]);
            (
                v.name,
                self.category_label(strings, cat).to_uppercase(),
                strings.vehicle_desc.replace("{name}", v.name),
            )
        };
        canvas.text(
            FontKind::Bold,
            35.0 * s,
            px1 + 2.0 * s,
            lay.title_y,
            TEXT,
            255,
            title,
        );

        let label_size = 11.5 * s;
        let value_size = 13.5 * s;
        let lw = canvas.text_left_vcenter(
            FontKind::Bold,
            label_size,
            px1 + 2.0 * s,
            lay.meta_y + 9.0 * s,
            TEXT_MUTED,
            245,
            strings.category_label,
        );
        canvas.text_left_vcenter(
            FontKind::Bold,
            value_size,
            px1 + 2.0 * s + lw + 10.0 * s,
            lay.meta_y + 9.0 * s,
            ACCENT,
            240,
            &meta_value,
        );

        canvas.wrap_text(
            FontKind::Regular,
            16.0 * s,
            &desc,
            lay.prev_w - 10.0 * s,
            23.0 * s,
            TEXT_DIM,
            238,
            px1 + 2.0 * s,
            lay.desc_y,
        );

        // Spawn button.
        let (bx1, by1, bx2, by2) = lay.button_rect();
        let hovered = hover.button;
        canvas.rect(
            bx1 + 2.0 * s,
            by1 + 4.0 * s,
            bx2 + 2.0 * s,
            by2 + 4.0 * s,
            BLACK,
            85,
            15.0 * s,
        );
        let fill = if hovered { ACCENT_HI } else { ACCENT };
        canvas.rect(bx1, by1, bx2, by2, fill, 255, 14.0 * s);
        if hovered {
            canvas.rect_outline(
                bx1,
                by1,
                bx2,
                by2,
                Rgb(255, 241, 180),
                200,
                14.0 * s,
                2.0 * s,
            );
        }
        let button_text = if is_random {
            strings.spawn_random
        } else {
            strings.spawn
        };
        let button_font = 18.5 * s;
        let bcy = by1 + lay.button_h * 0.5;
        canvas.text_left_vcenter(
            FontKind::Bold,
            button_font,
            bx1 + 24.0 * s,
            bcy,
            Rgb(12, 14, 16),
            255,
            button_text,
        );
        let cap_w = canvas.measure(FontKind::Bold, 12.5 * s, strings.key_enter)[0] + 22.0 * s;
        canvas.keycap(
            bx2 - 14.0 * s - cap_w,
            bcy,
            strings.key_enter,
            s,
            KeycapStyle::Primary,
        );

        // ---------------- Footer ----------------
        canvas.line(
            lay.ox + pad,
            lay.footer_line_y,
            lay.ox + lay.w - pad,
            lay.footer_line_y,
            Rgb(255, 255, 255),
            16,
            1.0 * s,
        );
        let mut fx = lay.ox + pad;
        let fcy = lay.footer_cy;
        let hints: [(&str, &str); 5] = [
            ("↑↓", strings.footer_select),
            ("←→", strings.footer_category),
            (strings.key_enter, strings.footer_spawn),
            ("PGUP/PGDN", strings.footer_scroll),
            ("BACKSPACE", strings.footer_close),
        ];
        for (key, label) in hints {
            let kw = canvas.keycap(fx, fcy, key, s, KeycapStyle::Footer);
            fx += kw + 6.0 * s;
            let tw = canvas.text_left_vcenter(
                FontKind::Regular,
                13.0 * s,
                fx,
                fcy,
                TEXT_DIM,
                238,
                label,
            );
            fx += tw + 14.0 * s;
        }

        // Right side: last vehicle (quick spawn) + total count.
        let mut rx = lay.ox + lay.w - pad;
        let count_text = strings
            .footer_count
            .replace("{n}", &VEHICLES.len().to_string());
        let cw = canvas.measure(FontKind::Regular, 13.0 * s, &count_text)[0];
        canvas.text_left_vcenter(
            FontKind::Regular,
            13.0 * s,
            rx - cw,
            fcy,
            TEXT_DIM,
            225,
            &count_text,
        );
        rx -= cw + 16.0 * s;
        // separator dot
        canvas.circle(rx, fcy, 2.0 * s, TEXT_MUTED, 200);
        rx -= 16.0 * s;
        let last_name = find_by_id(LAST_VEHICLE_ID.load(Ordering::Relaxed))
            .map(|(_, v)| v.name)
            .unwrap_or("—");
        let repeat_text = strings.footer_repeat.replace("{name}", last_name);
        let rw = canvas.measure(FontKind::Regular, 13.0 * s, &repeat_text)[0];
        canvas.text_left_vcenter(
            FontKind::Regular,
            13.0 * s,
            rx - rw,
            fcy,
            TEXT_DIM,
            238,
            &repeat_text,
        );
        rx -= rw + 6.0 * s;
        let quick = QUICK_KEY.load(Ordering::Relaxed);
        let quick_label = if quick == 0 {
            "—".to_string()
        } else {
            key_name(quick)
        };
        let kw = canvas.measure(FontKind::Bold, 10.5 * s, &quick_label)[0] + 16.0 * s;
        canvas.keycap(rx - kw, fcy, &quick_label, s, KeycapStyle::Footer);
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        if self.cursor_hidden_calls > 0 {
            restore_os_cursor(self.cursor_hidden_calls);
            self.cursor_hidden_calls = 0;
        }
    }
}

impl ImguiRenderLoop for Overlay {
    fn initialize<'a>(&'a mut self, ctx: &mut Context, render_context: &'a mut dyn RenderContext) {
        let regular = load_system_font(ctx, "segoeui.ttf");
        let bold = load_system_font(ctx, "segoeuib.ttf");
        let black = load_system_font(ctx, "seguibl.ttf");
        // Font 0 is Dear ImGui's built-in font; use it as a last-resort fallback so text never disappears.
        let fallback = ctx.fonts().fonts().first().copied().map(encode_font);
        self.fonts = FontSet {
            regular: regular.or(fallback),
            bold: bold.or(regular).or(fallback),
            black: black.or(bold).or(regular).or(fallback),
        };
        match render_context.load_texture(&self.atlas, self.atlas_w, self.atlas_h) {
            Ok(id) => {
                self.tex = Some(id);
                crate::logline!(
                    "Vehicle atlas loaded as texture {:?} ({}x{}).",
                    id,
                    self.atlas_w,
                    self.atlas_h
                );
            }
            Err(e) => crate::logline!("Couldn't load vehicle atlas texture: {e:?}."),
        }
        crate::logline!(
            "Overlay initialized: fonts regular={:?} bold={:?} black={:?}, language={}.",
            self.fonts.regular.is_some(),
            self.fonts.bold.is_some(),
            self.fonts.black.is_some(),
            self.lang.code()
        );
    }

    fn render(&mut self, ui: &mut Ui) {
        let now_i = Instant::now();
        let mut dt = now_i
            .saturating_duration_since(self.last_frame)
            .as_secs_f32();
        if !dt.is_finite() || dt < 0.0 {
            dt = 0.0;
        }
        dt = dt.min(0.1);
        self.last_frame = now_i;
        let now = now_i.saturating_duration_since(self.start).as_secs_f64();
        self.frame += 1;

        let (display, wheel) = {
            let io = ui.io();
            (
                [io.display_size[0].max(1.0), io.display_size[1].max(1.0)],
                io.mouse_wheel,
            )
        };
        if self.frame == 1 {
            crate::logline!("Overlay first frame ({}x{}).", display[0], display[1]);
        }

        // Focus + mouse. Prefer raw-input relative deltas because the game re-centres the hardware cursor.
        self.focused = game_window_foreground();
        let (raw_dx, raw_dy, raw_lmb, _raw_pending) = self.take_raw_mouse();
        let raw_seen = self
            .raw_mouse
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .seen;
        let lmb_down = if self.open && self.focused && raw_seen {
            if !self.vmouse_init {
                self.vmouse = [display[0] * 0.5, display[1] * 0.5];
                self.vmouse_init = true;
            }
            self.vmouse[0] = (self.vmouse[0] + raw_dx).clamp(0.0, (display[0] - 1.0).max(0.0));
            self.vmouse[1] = (self.vmouse[1] + raw_dy).clamp(0.0, (display[1] - 1.0).max(0.0));
            self.mouse = self.vmouse;
            self.mouse_inside = true;
            raw_lmb
        } else {
            let inside = self.update_mouse(display);
            self.vmouse_init = false;
            self.open && self.focused && inside && key_down(VK_LBUTTON)
        };

        // Open / close hotkey.
        let open_vk = OPEN_KEY.load(Ordering::Relaxed);
        let open_down = self.focused && open_vk != 0 && key_down(open_vk);
        if edge(&mut self.prev_open_down, open_down) {
            if self.open {
                self.close_menu();
                crate::logline!("Menu closed by hotkey.");
            } else {
                self.open_menu();
                crate::logline!("Menu opened.");
            }
        }

        // Losing focus (Alt-Tab) closes the menu and returns the cursor.
        if self.open && !self.focused {
            self.close_menu();
            crate::logline!("Menu closed: game window lost focus.");
        }

        // Smooth open animation.
        if self.open {
            self.open_t = (self.open_t + dt * 8.5).min(1.0);
        } else {
            self.open_t = 0.0;
        }
        let ease = 1.0 - (1.0 - self.open_t).powi(3);
        let s = (display[1] / 1080.0).clamp(0.5, 3.0);
        let slide = (1.0 - ease) * 18.0 * s;

        let mut close_requested = false;
        let mut spawn_requested = false;
        let mut lay_opt: Option<Layout> = None;
        let mut hover = Hover::default();

        if self.open {
            let lay = Layout::new(display, s, slide);
            // Rectangles for hit testing ignore the small entrance slide offset.
            let lay_hit = Layout::new(display, s, 0.0);

            if self.focused {
                // ---- Keyboard ----
                let enter = edge(&mut self.prev_enter, key_down(VK_RETURN));
                let back = edge(&mut self.prev_back, key_down(VK_BACK));
                let pgup = edge(&mut self.prev_pgup, key_down(VK_PRIOR));
                let pgdn = edge(&mut self.prev_pgdn, key_down(VK_NEXT));
                let home = edge(&mut self.prev_home, key_down(VK_HOME));
                let end = edge(&mut self.prev_end, key_down(VK_END));
                let up = self.rep_up.step(key_down(VK_UP), now, 0.36, 0.085);
                let down = self.rep_down.step(key_down(VK_DOWN), now, 0.36, 0.085);
                let left = self.rep_left.step(key_down(VK_LEFT), now, 0.36, 0.11);
                let right = self.rep_right.step(key_down(VK_RIGHT), now, 0.36, 0.11);

                if back {
                    close_requested = true;
                } else {
                    if up {
                        self.move_selection(-1);
                    }
                    if down {
                        self.move_selection(1);
                    }
                    if pgup {
                        self.move_selection(-(VISIBLE_ROWS as i32));
                    }
                    if pgdn {
                        self.move_selection(VISIBLE_ROWS as i32);
                    }
                    if home {
                        self.selected = 0;
                        self.ensure_visible();
                    }
                    if end {
                        self.selected = self.total_items() - 1;
                        self.ensure_visible();
                    }
                    if left {
                        self.set_category((self.category + CATEGORY_COUNT - 1) % CATEGORY_COUNT);
                    }
                    if right {
                        self.set_category((self.category + 1) % CATEGORY_COUNT);
                    }
                    if enter {
                        spawn_requested = true;
                    }
                }

                // ---- Mouse hit testing (layout without slide offset) ----
                if self.mouse_inside && self.open_t > 0.35 {
                    let (mx, my) = (self.mouse[0], self.mouse[1]);
                    for i in 0..CATEGORY_COUNT {
                        let (tx1, ty1, tx2, ty2) = lay_hit.tab_rect(i, 0.0);
                        if point_in(mx, my, tx1, ty1, tx2, ty2) {
                            hover.tab = Some(i);
                            break;
                        }
                    }
                    let (lcx1, lcy1, lcx2, lcy2) = lay_hit.list_clip();
                    let list_hovered = point_in(mx, my, lcx1, lcy1, lcx2, lcy2);
                    if list_hovered {
                        let rel_y = my - (lay_hit.list_y - self.scroll * lay_hit.row_step);
                        if rel_y >= 0.0 {
                            let idx = (rel_y / lay_hit.row_step).floor() as usize;
                            let within = rel_y - idx as f32 * lay_hit.row_step;
                            if idx < self.total_items() && within <= lay_hit.row_h {
                                hover.row = Some(idx);
                            }
                        }
                    }
                    let (bx1, by1, bx2, by2) = lay_hit.button_rect();
                    hover.button = point_in(mx, my, bx1, by1, bx2, by2);

                    // Mouse wheel over the list moves the selection.
                    if list_hovered && wheel.abs() > 0.0 {
                        let steps = (wheel.abs().round().max(1.0) as i32).min(3);
                        self.move_selection(-steps * wheel.signum() as i32);
                    }

                    let clicked = edge(&mut self.prev_lmb, lmb_down);
                    if clicked {
                        if let Some(tab) = hover.tab {
                            self.set_category(tab);
                        } else if let Some(row) = hover.row {
                            if row == self.selected {
                                spawn_requested = true;
                            } else {
                                self.selected = row;
                                self.ensure_visible();
                            }
                        } else if hover.button {
                            spawn_requested = true;
                        }
                    }
                } else {
                    self.prev_lmb = false;
                }
            } else {
                self.rep_up.reset();
                self.rep_down.reset();
                self.rep_left.reset();
                self.rep_right.reset();
                self.prev_enter = false;
                self.prev_back = false;
                self.prev_pgup = false;
                self.prev_pgdn = false;
                self.prev_home = false;
                self.prev_end = false;
                self.prev_lmb = false;
            }

            if close_requested {
                self.close_menu();
                crate::logline!("Menu closed (Backspace).");
            } else {
                // Animate scrolling toward the visible target.
                let factor = 1.0 - (-dt * 18.0).exp();
                self.scroll += (self.scroll_target - self.scroll) * factor;
                if (self.scroll_target - self.scroll).abs() < 0.002 {
                    self.scroll = self.scroll_target;
                }
                if self.open {
                    // Keep the cursor unclipped while the menu is on screen.
                    if self.focused && self.frame % 8 == 0 {
                        unsafe {
                            let _ = ClipCursor(None);
                        }
                    }
                    if spawn_requested {
                        self.spawn_selected();
                    }
                    if !self.first_open_logged {
                        self.first_open_logged = true;
                        crate::logline!(
                            "First menu frame: category={} selected={}.",
                            self.category,
                            self.selected
                        );
                    }
                    lay_opt = Some(lay);
                }
            }
        } else {
            self.prev_lmb = false;
            self.prev_enter = false;
            self.prev_back = false;
            self.prev_pgup = false;
            self.prev_pgdn = false;
            self.prev_home = false;
            self.prev_end = false;
            self.rep_up.reset();
            self.rep_down.reset();
            self.rep_left.reset();
            self.rep_right.reset();
        }

        // ---- Rendering ----
        if self.open {
            if let Some(lay) = lay_opt {
                let fonts = self.fonts.resolve(ui);
                let dl = unsafe { sys::igGetForegroundDrawList() };
                let canvas = Canvas {
                    dl,
                    fonts,
                    alpha: ease,
                };
                self.draw_panel(&canvas, &lay, &hover, display, slide);
                if self.mouse_inside {
                    self.draw_cursor(&canvas, s);
                }
            }
        }
        self.draw_notes(ui, display, s);
    }

    fn before_wnd_proc(
        &self,
        _hwnd: HWND,
        umsg: u32,
        _wparam: WPARAM,
        lparam: LPARAM,
    ) -> BeforeWndProc {
        if self.open && umsg == WM_INPUT {
            let mut raw = RAWINPUT::default();
            let mut size = std::mem::size_of::<RAWINPUT>() as u32;
            let header_size = std::mem::size_of::<RAWINPUTHEADER>() as u32;
            let got = unsafe {
                GetRawInputData(
                    HRAWINPUT(lparam.0 as *mut c_void),
                    RID_INPUT,
                    Some(&mut raw as *mut _ as *mut c_void),
                    &mut size,
                    header_size,
                )
            };
            if got != u32::MAX && matches!(RID_DEVICE_INFO_TYPE(raw.header.dwType), RIM_TYPEMOUSE) {
                let mouse = unsafe { raw.data.mouse };
                let button_flags = unsafe { mouse.Anonymous.Anonymous.usButtonFlags } as u32;
                let mut state = self.raw_mouse.lock().unwrap_or_else(|e| e.into_inner());
                if (button_flags & RI_MOUSE_LEFT_BUTTON_DOWN) != 0 {
                    state.lmb_down = true;
                    state.pending = true;
                }
                if (button_flags & RI_MOUSE_LEFT_BUTTON_UP) != 0 {
                    state.lmb_down = false;
                    state.pending = true;
                }
                let absolute = (mouse.usFlags.0 & MOUSE_MOVE_ABSOLUTE.0) != 0;
                if !absolute {
                    state.dx += mouse.lLastX as f32;
                    state.dy += mouse.lLastY as f32;
                    if mouse.lLastX != 0 || mouse.lLastY != 0 {
                        state.pending = true;
                    }
                }
                if !state.seen {
                    state.seen = true;
                    crate::logline!("Raw mouse input detected; using the virtual menu cursor.");
                }
            }
        }
        BeforeWndProc::Continue
    }

    fn message_filter(&self, _io: &hudhook::imgui::Io) -> MessageFilter {
        if self.open {
            MessageFilter::InputAll
        } else {
            MessageFilter::empty()
        }
    }
}
