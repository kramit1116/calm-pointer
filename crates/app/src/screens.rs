//! What is in the window: one screen at a time, built from Windows' own controls so that the keyboard, Narrator and
//! high contrast work as people expect. Only the dot and the threads are drawn by us, and each has words beside it.
//!
//! Places and sizes are in pixels at 100 % scaling and multiplied by the screen's scale.

use crate::follow::Recorder;
use crate::look::{Shape, colours, draw, font};
use crate::strings::{Words, fill, key_name, words};
use crate::win::{self, App, wide, with};
use crate::{hook, startup};
use calm::setup::{self, FOLLOW_MS, LAP_MS, LEAD_IN_MS};
use calm::{Language, Point, Settings, Shake, measure};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, DeleteObject, HDC, HFONT, InvalidateRect};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{
    TBM_SETPAGESIZE, TBM_SETPOS, TBM_SETRANGE, TBM_SETTHUMBLENGTH, TBS_FIXEDLENGTH, TBS_NOTICKS,
};
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Not in windows-sys under these features: the slider's "where are you", and right-aligned text.
const TBM_GETPOS: u32 = WM_USER;
const SS_RIGHT: u32 = 2;

pub const WIDTH: i32 = 640;
pub const HEIGHT: i32 = 640;
/// The dot's way: its middle and how far it goes each way.
const MIDDLE: (i32, i32) = (320, 360);
const REACH: (i32, i32) = (250, 150);

// Control ids. 1 is Enter and 2 is Esc.
const STATE: i32 = 10;
const LEVEL: i32 = 11;
const KEY_LINE: i32 = 12;
const SECONDS: i32 = 13;
const DETAILS_TEXT: i32 = 14;
const KEY_NOTE: i32 = 16;
const TOGGLE: i32 = 100;
const SLIDER: i32 = 101;
const AGAIN: i32 = 102;
const SECOND: i32 = 103;
const STARTUP: i32 = 104;
const ENGLISH: i32 = 105;
const HINDI: i32 = 106;
const CHANGE_KEY: i32 = 107;
const QUIT: i32 = 108;
const SOUNDS: i32 = 109;
const START: i32 = 200;
const SKIP: i32 = 201;
const NEXT: i32 = 202;
const BACK: i32 = 203;
const DETAILS: i32 = 204;
const ONE: i32 = 210;
const TWO: i32 = 211;
const CROSS: i32 = 212;
const DONE: i32 = 220;
const LESS: i32 = 110;
const MORE: i32 = 111;
const TWICE: i32 = 213;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    #[default]
    Main,
    Intro,
    Follow,
    Thread,
    Try,
    Key,
}

/// What following the dot gave: the last round of the hand and the calmed pointer, and the measurement.
#[derive(Clone, Default)]
pub struct Studied {
    pub hand: Vec<Point>,
    pub calmed: Vec<Point>,
    pub shake: Option<Shake>,
}

#[derive(Default)]
pub struct Ui {
    pub screen: Screen,
    controls: Vec<(i32, HWND)>,
    fonts: Vec<HFONT>,
    pub scale: f64,
    recorder: Option<Recorder>,
    key_first: bool,
    /// When the last press on the double-click button was let go.
    let_go: Option<u32>,
    pub result: Studied,
    /// For pictures: where the dot is when no one follows it.
    pub still_clock: u64,
}

impl Ui {
    fn control(&self, id: i32) -> Option<HWND> {
        self.controls.iter().find(|c| c.0 == id).map(|c| c.1)
    }
}

fn scale_of(window: HWND) -> f64 {
    #[cfg(feature = "test-hooks")]
    if let Some(s) = std::env::var("CALM_SCALE").ok().and_then(|s| s.parse::<f64>().ok()) {
        return s;
    }
    // SAFETY: reads a number about our window.
    let dpi = unsafe { GetDpiForWindow(window) };
    if dpi == 0 { 1.0 } else { f64::from(dpi) / 96.0 }
}

/// The screen's scaling, less if the window would not fit: a small laptop set to large text is common among the
/// people this is for. At the smallest it can come to, buttons are still 40 pixels and more.
fn fitting(window: HWND) -> f64 {
    let wanted = scale_of(window);
    let work = work_area();
    let room = f64::from(work.bottom - work.top) / f64::from(HEIGHT + 48);
    let across = f64::from(work.right - work.left) / f64::from(WIDTH + 16);
    wanted.min(room.min(across).max(0.85))
}

/// The screen less the taskbar.
fn work_area() -> RECT {
    let mut r = RECT { left: 0, top: 0, right: 1024, bottom: 728 };
    // SAFETY: writes one RECT.
    unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut r).cast(), 0) };
    r
}

/// The scaling has changed.
pub fn rescale(window: HWND) {
    let scale = fitting(window);
    with(|a| a.ui.scale = scale);
    size(window);
    rebuild();
}

pub fn start(window: HWND, set_up: bool, has_key: bool) {
    let scale = fitting(window);
    with(|a| a.ui.scale = scale);
    size(window);
    with(|a| a.ui.key_first = !has_key && !a.config.set_up);
    go(if !has_key {
        Screen::Key
    } else if set_up {
        Screen::Main
    } else {
        Screen::Intro
    });
    if !has_key && let Some(language) = with(|a| a.language()) {
        set_text(KEY_NOTE, words(language).key_taken);
    }
}

fn size(window: HWND) {
    let Some(scale) = with(|a| a.ui.scale) else { return };
    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
    let px = |v: i32| (f64::from(v) * scale).round() as i32;
    let mut r = RECT { left: 0, top: 0, right: px(WIDTH), bottom: px(HEIGHT) };
    // SAFETY: sizes our own window.
    unsafe {
        AdjustWindowRectExForDpi(&mut r, style, 0, 0, (96.0 * scale) as u32);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        // In the middle, wholly on the screen.
        let work = work_area();
        let x = work.left + ((work.right - work.left - w) / 2).max(0);
        let y = work.top + ((work.bottom - work.top - h) / 2).max(0);
        SetWindowPos(window, null_mut(), x, y, w, h, SWP_NOZORDER);
    }
}

/// The window has been opened again.
pub fn shown() {
    if with(|a| a.ui.screen == Screen::Main) == Some(true) {
        rebuild();
    }
}

/// The window is being put away: whatever was half done is left, and the calm is as it was.
pub fn leave() {
    let Some(screen) = with(|a| a.ui.screen) else { return };
    if screen != Screen::Main {
        go(Screen::Main);
    }
}

/// Leaves the present screen and builds another.
pub fn go(screen: Screen) {
    let Some(before) = with(|a| {
        let before = a.ui.screen;
        a.ui.screen = screen;
        before
    }) else {
        return;
    };
    let window = with(|a| a.window).unwrap_or(null_mut());
    if before == Screen::Follow && screen != Screen::Follow {
        // SAFETY: our own timer.
        unsafe { KillTimer(window, 1) };
        let recorder = with(|a| {
            a.set_on(a.on);
            a.ui.recorder.take()
        });
        drop(recorder);
    }
    if before == Screen::Try && screen != Screen::Try {
        with(|a| {
            a.set_on(a.on);
            a.hook.set_settings(a.filter());
        });
    }
    if before == Screen::Key
        && screen != Screen::Key
        && let Some(key) = with(|a| a.config.key)
    {
        let has_key = key_name(key).is_some() && win::take_key(window, key);
        with(|a| a.has_key = has_key);
    }
    match screen {
        Screen::Key => win::drop_key(window),
        Screen::Try => {
            with(|a| {
                a.ui.let_go = None;
                a.hook.set_settings(a.filter());
                a.hook.post(hook::SET_ON, 1);
            });
        }
        _ => {}
    }
    rebuild();
}

/// The window came to the front, or left it.
pub fn activated(active: bool) {
    let Some((window, screen, key)) = with(|a| (a.window, a.ui.screen, a.config.key)) else { return };
    match screen {
        // The key is let go of only while it is being asked for in front of the person.
        Screen::Key if active => win::drop_key(window),
        Screen::Key => {
            let has_key = key_name(key).is_some() && win::take_key(window, key);
            with(|a| a.has_key = has_key);
        }
        // Someone was called away: what the pointer does now is not their hand following the dot.
        Screen::Follow if !active => go(Screen::Intro),
        _ => {}
    }
}

/// Watches the double-click button, to learn how quickly this person presses twice on purpose.
pub fn mouse_seen(msg: &MSG) {
    if !matches!(msg.message, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP) || msg.hwnd != control(TWICE) {
        return;
    }
    if msg.message == WM_LBUTTONUP {
        with(|a| a.ui.let_go = Some(msg.time));
        return;
    }
    let Some(Some(let_go)) = with(|a| a.ui.let_go.take()) else { return };
    let gap = msg.time.wrapping_sub(let_go);
    if gap > 1000 {
        return;
    }
    let Some(language) = with(|a| {
        a.config.settings = a.config.settings.allow_double(u64::from(gap));
        a.save();
        a.language()
    }) else {
        return;
    };
    set_text(TWICE, words(language).twice_done);
}

/// One screen's controls, being made.
struct Build<'a> {
    window: HWND,
    scale: f64,
    w: &'a Words,
    body: HFONT,
    title: HFONT,
    large: HFONT,
    small: HFONT,
    made: Vec<(i32, HWND)>,
}

impl Build<'_> {
    #[allow(clippy::too_many_arguments)]
    fn make(&mut self, class: &str, id: i32, text: &str, style: u32, at: (i32, i32, i32, i32), f: HFONT) -> HWND {
        let px = |v: i32| (f64::from(v) * self.scale).round() as i32;
        // SAFETY: a child of our window; the strings live across the call.
        unsafe {
            let h = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(text).as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                px(at.0),
                px(at.1),
                px(at.2),
                px(at.3),
                self.window,
                id as usize as HMENU,
                GetModuleHandleW(null()),
                null(),
            );
            SendMessageW(h, WM_SETFONT, f as usize, 1);
            self.made.push((id, h));
            h
        }
    }

    fn text(&mut self, id: i32, text: &str, at: (i32, i32, i32, i32), f: HFONT) {
        self.make("STATIC", id, text, 0, at, f);
    }
    fn button(&mut self, id: i32, text: &str, at: (i32, i32, i32, i32)) -> HWND {
        self.make("BUTTON", id, text, WS_TABSTOP | BS_PUSHBUTTON as u32 | BS_MULTILINE as u32, at, self.body)
    }
    fn tick_box(&mut self, id: i32, text: &str, at: (i32, i32, i32, i32), on: bool) {
        let h = self.make("BUTTON", id, text, WS_TABSTOP | BS_AUTOCHECKBOX as u32, at, self.body);
        // SAFETY: our own control.
        unsafe { SendMessageW(h, BM_SETCHECK, usize::from(on), 0) };
    }
    /// The slider with its name above and a large button at each end: its knob is small for a shaking hand.
    fn slider(&mut self, y: i32, level: u8) {
        let (w, body, small) = (self.w, self.body, self.small);
        self.text(0, w.how_calm, (24, y, 300, 28), body);
        let value = fill(w.level, &[&level.to_string()]);
        self.make("STATIC", LEVEL, &value, SS_RIGHT, (376, y, 240, 28), body);
        self.button(LESS, w.less_calm, (24, y + 30, 150, 56));
        // The name must come just before the slider, for Narrator to say it.
        self.text(0, w.how_calm, (0, 0, 0, 0), small);
        let h = self.make(
            "msctls_trackbar32",
            SLIDER,
            w.how_calm,
            WS_TABSTOP | TBS_NOTICKS | TBS_FIXEDLENGTH,
            (182, y + 32, 276, 52),
            body,
        );
        // SAFETY: messages to our own control.
        unsafe {
            SendMessageW(h, TBM_SETTHUMBLENGTH, (46.0 * self.scale) as usize, 0);
            SendMessageW(h, TBM_SETRANGE, 1, (isize::from(Settings::MAX_LEVEL)) << 16);
            SendMessageW(h, TBM_SETPAGESIZE, 0, 2);
            SendMessageW(h, TBM_SETPOS, 1, isize::from(level));
        }
        self.button(MORE, w.more_calm, (466, y + 30, 150, 56));
    }
}

/// Makes the present screen afresh: after a change of screen, language or scale.
pub fn rebuild() {
    let Some((window, screen, old, old_fonts, language)) = with(|a| {
        let language = a.language();
        (a.window, a.ui.screen, std::mem::take(&mut a.ui.controls), std::mem::take(&mut a.ui.fonts), language)
    }) else {
        return;
    };
    // SAFETY: our own controls and fonts; the fonts are deleted after the controls that used them.
    unsafe {
        for (_, h) in old {
            DestroyWindow(h);
        }
        for f in old_fonts {
            DeleteObject(f);
        }
    }
    let scale = with(|a| a.ui.scale).unwrap_or(1.0);
    let px = |v: f64| (v * scale).round() as i32;
    let w = words(language);
    let mut b = Build {
        window,
        scale,
        w,
        body: font(px(19.0), false, language),
        title: font(px(30.0), true, language),
        large: font(px(23.0), false, language),
        small: font(px(16.0), false, language),
        made: vec![],
    };
    let Some((config, on, has_key, result)) = with(|a| (a.config, a.on, a.has_key, a.ui.result.clone())) else {
        return;
    };
    let key = key_name(config.key).unwrap_or_default();
    // SAFETY: titles our own window.
    unsafe { SetWindowTextW(window, wide(w.title).as_ptr()) };
    let (body, title, large, small) = (b.body, b.title, b.large, b.small);
    let hindi = font(px(19.0), false, Language::Hindi);
    let focus = match screen {
        Screen::Main => {
            b.text(0, w.title, (24, 16, 440, 48), title);
            b.text(STATE, if on { w.on } else { w.off }, (24, 70, 592, 34), large);
            let first = b.button(TOGGLE, if on { w.switch_off } else { w.switch_on }, (24, 110, 300, 56));
            b.slider(186, config.settings.level);
            b.button(AGAIN, w.follow_again, (24, 300, 340, 48));
            b.tick_box(SECOND, w.ignore_second, (24, 360, 592, 48), config.ignore_second);
            b.tick_box(STARTUP, w.start_with_windows, (24, 410, 290, 48), startup::is_on());
            b.tick_box(SOUNDS, w.sounds, (326, 410, 290, 48), config.sounds);
            b.text(0, w.language, (24, 476, 150, 28), body);
            for (id, name, is, x) in
                [(ENGLISH, "English", Language::English, 180), (HINDI, "हिन्दी", Language::Hindi, 330)]
            {
                let group = if id == ENGLISH { WS_GROUP | WS_TABSTOP } else { 0 };
                let face = if is == Language::Hindi { hindi } else { body };
                let h = b.make("BUTTON", id, name, group | BS_AUTORADIOBUTTON as u32, (x, 464, 140, 48), face);
                // SAFETY: our own control.
                unsafe { SendMessageW(h, BM_SETCHECK, usize::from(language == is), 0) };
            }
            let line = if has_key { fill(w.key_is, &[&key]) } else { w.no_key.to_string() };
            b.make("STATIC", KEY_LINE, &line, WS_GROUP, (24, 530, 370, 52), body);
            b.button(CHANGE_KEY, w.change_key, (404, 524, 212, 48));
            b.text(0, w.promise, (24, 586, 396, 48), small);
            b.button(QUIT, w.quit, (436, 584, 180, 48));
            first
        }
        Screen::Intro => {
            b.text(0, w.see_title, (40, 40, 560, 100), title);
            b.text(0, w.see_help, (40, 150, 560, 110), large);
            let first = b.button(START, w.start, (40, 540, 280, 64));
            // Once set up there is nothing to skip: going back must leave everything as it was.
            b.button(SKIP, if config.set_up { w.back } else { w.skip }, (440, 548, 160, 48));
            first
        }
        Screen::Follow => {
            b.text(0, w.follow_title, (24, 16, 592, 44), title);
            b.text(0, w.follow_help, (24, 66, 592, 30), large);
            b.text(SECONDS, &fill(w.seconds_left, &[&(FOLLOW_MS / 1000).to_string()]), (24, 104, 300, 28), body);
            b.button(BACK, w.back, (24, 576, 160, 48))
        }
        Screen::Thread => {
            b.text(0, w.thread_title, (24, 16, 592, 80), title);
            let words = match result.shake.map(|s| s.beat_hz) {
                Some(Some(_)) => w.thread_legend,
                Some(None) => w.uneven,
                None => w.steady,
            };
            b.text(0, words, (24, 100, 592, 70), large);
            b.button(BACK, w.back, (24, 576, 140, 48));
            if let Some(Shake { beat_hz: Some(hz), size_px }) = result.shake {
                b.button(DETAILS, w.details, (180, 576, 200, 48));
                let text = fill(w.details_text, &[&format!("{hz:.1}"), &format!("{size_px:.0}")]);
                b.make("STATIC", DETAILS_TEXT, &text, 0, (24, 536, 592, 28), body);
                if let Some(&(_, h)) = b.made.last() {
                    // SAFETY: hidden until asked for.
                    unsafe { ShowWindow(h, SW_HIDE) };
                }
            }
            b.button(NEXT, w.next, (436, 576, 180, 48))
        }
        Screen::Try => {
            b.text(0, w.try_title, (24, 16, 480, 44), title);
            b.text(0, w.try_help, (24, 70, 500, 72), large);
            let first = b.button(ONE, w.one, (70, 180, 160, 56));
            b.button(TWO, w.two, (340, 270, 160, 56));
            b.button(CROSS, w.cross, (568, 16, 48, 48));
            b.slider(382, config.settings.level);
            b.button(TWICE, w.twice, (24, 500, 592, 56));
            b.button(BACK, w.back, (24, 576, 160, 48));
            b.button(NEXT, w.next, (436, 576, 180, 48));
            first
        }
        Screen::Key => {
            b.text(0, w.key_title, (40, 40, 560, 100), title);
            b.text(KEY_LINE, &fill(w.key_help, &[&key]), (40, 160, 560, 90), large);
            b.text(KEY_NOTE, "", (40, 270, 560, 90), large);
            b.button(DONE, w.done, (40, 548, 220, 56))
        }
    };
    let fonts = vec![body, title, large, small, hindi];
    let made = b.made;
    with(|a| {
        a.ui.controls = made;
        a.ui.fonts = fonts;
    });
    // SAFETY: our own window and control.
    unsafe {
        InvalidateRect(window, null(), 1);
        SetFocus(focus);
    }
}

fn control(id: i32) -> HWND {
    with(|a| a.ui.control(id)).flatten().unwrap_or(null_mut())
}

fn set_text(id: i32, text: &str) {
    let h = control(id);
    if !h.is_null() {
        // SAFETY: our own control; the string lives across the call.
        unsafe { SetWindowTextW(h, wide(text).as_ptr()) };
    }
}

/// The calm was switched: the main screen says so.
pub fn refresh_state() {
    let Some((on, language, screen)) = with(|a| (a.on, a.language(), a.ui.screen)) else { return };
    if screen == Screen::Main {
        let w = words(language);
        set_text(STATE, if on { w.on } else { w.off });
        set_text(TOGGLE, if on { w.switch_off } else { w.switch_on });
    }
}

/// Enter: the button in hand, or else the screen's main one.
pub fn enter(focus: HWND) {
    let Some((screen, ours)) = with(|a| (a.ui.screen, a.ui.controls.iter().any(|c| c.1 == focus && c.0 >= TOGGLE)))
    else {
        return;
    };
    if ours {
        // SAFETY: a click on our own button.
        unsafe { SendMessageW(focus, BM_CLICK, 0, 0) };
        return;
    }
    clicked(match screen {
        Screen::Main => return,
        Screen::Intro => START,
        Screen::Follow => return,
        Screen::Thread | Screen::Try => NEXT,
        Screen::Key => DONE,
    });
}

/// Whether the key was asked for before anything else. Answers once.
fn with_ui_key_first() -> bool {
    with(|a| std::mem::take(&mut a.ui.key_first)) == Some(true)
}

fn apply(a: &mut App) {
    a.hook.set_settings(a.filter());
    a.save();
}

pub fn clicked(id: i32) {
    let Some((screen, set_up, window)) = with(|a| (a.ui.screen, a.config.set_up, a.window)) else { return };
    let checked = || {
        // SAFETY: asks our own control.
        unsafe { SendMessageW(control(id), BM_GETCHECK, 0, 0) == 1 }
    };
    match id {
        IDCANCEL => match screen {
            // SAFETY: closing puts the window away.
            Screen::Main => unsafe {
                PostMessageW(window, WM_CLOSE, 0, 0);
            },
            Screen::Intro => clicked(SKIP),
            _ => clicked(BACK),
        },
        TOGGLE => win::toggle(),
        AGAIN => go(Screen::Intro),
        SECOND => {
            let on = checked();
            with(|a| {
                a.config.ignore_second = on;
                apply(a);
            });
        }
        STARTUP => startup::set(checked()),
        SOUNDS => {
            let on = checked();
            with(|a| {
                a.config.sounds = on;
                a.save();
            });
        }
        ENGLISH | HINDI => {
            with(|a| {
                a.config.language = Some(if id == HINDI { Language::Hindi } else { Language::English });
                a.save();
            });
            rebuild();
            // SAFETY: keeps the keyboard where it was.
            unsafe { SetFocus(control(id)) };
        }
        CHANGE_KEY => go(Screen::Key),
        QUIT => win::quit(window),
        START => follow(window),
        SKIP if set_up => go(Screen::Main),
        SKIP => {
            with(|a| {
                a.config.settings = Settings::default();
                apply(a);
            });
            go(Screen::Try);
        }
        LESS | MORE => {
            let level = with(|a| a.config.settings.level).unwrap_or(0);
            let level = if id == MORE { (level + 1).min(Settings::MAX_LEVEL) } else { level.saturating_sub(1) };
            // SAFETY: moves our own slider.
            unsafe { SendMessageW(control(SLIDER), TBM_SETPOS, 1, isize::from(level)) };
            slid(control(SLIDER));
        }
        NEXT => go(if screen == Screen::Thread { Screen::Try } else { Screen::Key }),
        BACK => go(match screen {
            Screen::Follow | Screen::Thread => Screen::Intro,
            Screen::Try => Screen::Intro,
            Screen::Intro | Screen::Key | Screen::Main => Screen::Main,
        }),
        DETAILS => {
            // SAFETY: shows our own control.
            unsafe { ShowWindow(control(DETAILS_TEXT), SW_SHOW) };
        }
        ONE | TWO | CROSS => {
            if let Some(language) = with(|a| a.language()) {
                let w = words(language);
                set_text(id, if id == CROSS { "✓" } else { w.pressed });
            }
        }
        DONE => {
            // A key that cannot be had is said at once, not named as if it worked.
            let Some(key) = with(|a| a.config.key) else { return };
            if key_name(key).is_none() || !win::take_key(window, key) {
                if let Some(language) = with(|a| a.language()) {
                    set_text(KEY_NOTE, words(language).key_taken);
                }
                return;
            }
            // Asked for a key first, because another program had ours: setting up is still to come.
            if with_ui_key_first() {
                go(Screen::Intro);
                return;
            }
            with(|a| {
                a.config.set_up = true;
                a.save();
            });
            go(Screen::Main);
        }
        _ => {}
    }
}

/// The slider has moved: the calm changes at once.
pub fn slid(slider: HWND) {
    if slider != control(SLIDER) {
        return;
    }
    // SAFETY: asks our own control.
    let level = unsafe { SendMessageW(slider, TBM_GETPOS, 0, 0) }.clamp(0, isize::from(Settings::MAX_LEVEL)) as u8;
    let Some(language) = with(|a| {
        if a.config.settings.level != level {
            a.config.settings.level = level;
            apply(a);
        }
        a.language()
    }) else {
        return;
    };
    set_text(LEVEL, &fill(words(language).level, &[&level.to_string()]));
}

/// Starts the dot.
fn follow(window: HWND) {
    go(Screen::Follow);
    let Some(scale) = with(|a| a.ui.scale) else { return };
    let mut middle = POINT { x: (f64::from(MIDDLE.0) * scale) as i32, y: (f64::from(MIDDLE.1) * scale) as i32 };
    // SAFETY: places the pointer on the dot, so that both begin together, and starts our own timer.
    unsafe {
        // What is measured is the hand itself.
        with(|a| a.hook.post(hook::SET_ON, 0));
        ClientToScreen(window, &mut middle);
        SetCursorPos(middle.x, middle.y);
        SetTimer(window, 1, 16, None);
    }
    with(|a| a.ui.recorder = Some(Recorder::start((middle.x, middle.y))));
}

pub fn tick() {
    let Some((window, clock, done, language)) = with(|a| {
        let language = a.language();
        a.ui.recorder.as_ref().map(|r| (a.window, r.clock(), r.done(), language))
    })
    .flatten() else {
        return;
    };
    if done {
        let Some((recorder, scale)) = with(|a| (a.ui.recorder.take(), a.ui.scale)) else { return };
        if let Some(recorder) = recorder {
            let reports = recorder.finish();
            with(|a| study(a, &reports, scale));
        }
        go(Screen::Thread);
        return;
    }
    let left = (FOLLOW_MS.saturating_sub(clock)).div_ceil(1000);
    set_text(SECONDS, &fill(words(language).seconds_left, &[&left.to_string()]));
    let area = area(window);
    // SAFETY: asks for our own window to be painted.
    unsafe { InvalidateRect(window, &area, 0) };
}

/// Measures, sets the calm to match, and keeps the two threads to show.
pub fn study(a: &mut App, reports: &[(u64, Point)], scale: f64) {
    let reach = [f64::from(REACH.0) * scale, f64::from(REACH.1) * scale];
    let errors: Vec<Point> = setup::every_tick(reports, LEAD_IN_MS, FOLLOW_MS)
        .into_iter()
        .enumerate()
        .map(|(i, p)| {
            let dot = setup::dot(LEAD_IN_MS + i as u64 * calm::TICK_MS);
            [p[0] - dot[0] * reach[0], p[1] - dot[1] * reach[1]]
        })
        .collect();
    let shake = measure(&errors);
    a.config.settings = a.config.settings.suggested(shake);
    let hand = setup::every_tick(reports, FOLLOW_MS - LAP_MS, FOLLOW_MS);
    let calmed = setup::calmed(&hand, a.filter());
    a.ui.result = Studied { hand, calmed, shake };
    apply(a);
}

/// Where the dot and the threads are drawn.
fn area(window: HWND) -> RECT {
    let scale = with(|a| a.ui.scale).unwrap_or_else(|| scale_of(window));
    let px = |v: i32| (f64::from(v) * scale).round() as i32;
    RECT {
        left: px(MIDDLE.0 - REACH.0 - 50),
        top: px(MIDDLE.1 - REACH.1 - 30),
        right: px(MIDDLE.0 + REACH.0 + 50),
        bottom: px(MIDDLE.1 + REACH.1 + 20),
    }
}

/// The wavy line that becomes a straight one: the program's mark.
fn mark(scale: f64, x: f64, y: f64, width: f64) -> Vec<Point> {
    (0..=120)
        .map(|i| {
            let t = f64::from(i) / 120.0;
            let calm = (1.0 - t / 0.6).max(0.0);
            [(x + width * t) * scale, (y + 14.0 * calm * calm.sqrt() * (t * 52.0).sin()) * scale]
        })
        .collect()
}

pub fn paint(dc: HDC) {
    let Some((window, screen, scale, clock, result)) = with(|a| {
        let clock = a.ui.recorder.as_ref().map_or(a.ui.still_clock, Recorder::clock);
        (a.window, a.ui.screen, a.ui.scale, clock, a.ui.result.clone())
    }) else {
        return;
    };
    let c = colours();
    let px = |v: i32| (f64::from(v) * scale).round() as i32;
    // SAFETY: `dc` is the context Windows gave us to paint with.
    unsafe {
        match screen {
            Screen::Main => {
                let area = RECT { left: px(470), top: px(20), right: px(620), bottom: px(64) };
                let line = mark(scale, 6.0, 22.0, 138.0);
                draw(dc, area, c.paper, &[Shape::Line(&line, 2.5 * scale, c.indigo)]);
            }
            Screen::Intro => {
                let area = RECT { left: px(40), top: px(290), right: px(600), bottom: px(500) };
                let line = mark(scale, 40.0, 100.0, 440.0);
                let end = [500.0 * scale, 100.0 * scale];
                draw(
                    dc,
                    area,
                    c.paper,
                    &[Shape::Line(&line, 3.0 * scale, c.indigo), Shape::Dot(end, 18.0 * scale, c.indigo)],
                );
            }
            Screen::Follow | Screen::Thread => {
                let area = area(window);
                let middle = [f64::from(px(MIDDLE.0) - area.left), f64::from(px(MIDDLE.1) - area.top)];
                let reach = [f64::from(REACH.0) * scale, f64::from(REACH.1) * scale];
                let place = |p: &Point| [middle[0] + p[0], middle[1] + p[1]];
                if screen == Screen::Follow {
                    let way: Vec<Point> = (0..=200)
                        .map(|i| {
                            let d = setup::dot(i * LAP_MS / 200);
                            place(&[d[0] * reach[0], d[1] * reach[1]])
                        })
                        .collect();
                    let d = setup::dot(clock);
                    let at = place(&[d[0] * reach[0], d[1] * reach[1]]);
                    draw(
                        dc,
                        area,
                        c.paper,
                        &[Shape::Line(&way, 1.0 * scale, c.grey), Shape::Dot(at, 17.0 * scale, c.indigo)],
                    );
                } else {
                    let hand: Vec<Point> = result.hand.iter().map(place).collect();
                    let calmed: Vec<Point> = result.calmed.iter().map(place).collect();
                    draw(
                        dc,
                        area,
                        c.paper,
                        &[Shape::Line(&hand, 1.5 * scale, c.grey), Shape::Line(&calmed, 3.0 * scale, c.indigo)],
                    );
                }
            }
            Screen::Try | Screen::Key => {}
        }
    }
}

/// On the screen that asks for a key, a key press is the answer. `true` if it was taken as one.
pub fn key_pressed(vk: u32) -> bool {
    if with(|a| a.ui.screen == Screen::Key) != Some(true) {
        return false;
    }
    // Keys that move about the window keep doing so: Tab, Enter, Esc, Space, the arrows, Shift, Ctrl and Alt.
    if matches!(vk, 0x09 | 0x0D | 0x1B | 0x20 | 0x25..=0x28 | 0x10..=0x12) {
        return false;
    }
    let Some((window, language)) = with(|a| (a.window, a.language())) else { return false };
    let w = words(language);
    let note = match key_name(vk) {
        None => w.key_typing.to_string(),
        Some(name) => {
            if win::take_key(window, vk) {
                // Held only while another screen shows, so that pressing it here does not switch.
                win::drop_key(window);
                with(|a| {
                    a.config.key = vk;
                    a.save();
                });
                set_text(KEY_LINE, &fill(w.key_help, &[&name]));
                String::new()
            } else {
                w.key_taken.to_string()
            }
        }
    };
    set_text(KEY_NOTE, &note);
    // SAFETY: asks who has the keyboard; keeps it on the button if nobody does.
    unsafe {
        if GetFocus().is_null() {
            SetFocus(control(DONE));
        }
    }
    true
}
