//! The program around the hook: one instance, the message loop, the on/off key and the tray.

use crate::strings::{key_name, words};
use crate::{hook, screens, startup, store};
use calm::{Config, Language, Settings};
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, HBRUSH, HDC, InvalidateRect, PAINTSTRUCT, SetBkColor,
    SetTextColor,
};
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Controls::{
    ICC_BAR_CLASSES, ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx,
};
use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetDoubleClickTime, GetFocus, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey,
};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: &str = "CalmPointerMain";
/// Another start of the program asks this one to show itself.
const SHOW: u32 = WM_APP + 21;
/// For the checks: passed on to the hook thread.
const DROP_HOOK: u32 = WM_APP + 22;
const TRAY: u32 = WM_APP + 23;
/// The window was brought to the front, or left it. Acted on after Windows has finished doing so.
const ACTIVATED: u32 = WM_APP + 25;
const TOGGLE: i32 = 1;
/// The icon's number among the program's resources (see build.rs).
const ICON: *const u16 = std::ptr::without_provenance(1);

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// What the whole program shares, on the window's thread.
pub struct App {
    pub window: HWND,
    pub config: Config,
    pub on: bool,
    /// Whether the on/off key is ours. No screen names a key that is not.
    pub has_key: bool,
    pub hook: hook::Hook,
    pub ui: screens::Ui,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Runs `f` on the program's state. `None` if there is none yet, or if it is already in hand: Windows calls us back
/// from inside many of its own calls, and those calls must not be made while the state is held.
pub fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

impl App {
    pub fn language(&self) -> Language {
        #[cfg(feature = "test-hooks")]
        if let Ok(l) = std::env::var("CALM_LANG") {
            return if l == "hi" { Language::Hindi } else { Language::English };
        }
        self.config.language.unwrap_or_else(|| {
            // SAFETY: reads a number. 0x39 is Hindi's primary language id.
            if unsafe { GetUserDefaultUILanguage() } & 0x3FF == 0x39 { Language::Hindi } else { Language::English }
        })
    }

    /// The settings the filter is to run on now.
    pub fn filter(&self) -> Settings {
        let mut settings = self.config.filter(double_click_ms());
        // While the person shows how they double-click, both presses have to arrive.
        if self.ui.screen == screens::Screen::Try {
            settings.bounce_ms = 0;
        }
        settings
    }

    pub fn save(&self) {
        // A file that cannot be written is no reason to stop calming the pointer.
        let _ = store::save(&self.config);
    }

    pub fn set_on(&mut self, on: bool) {
        self.on = on;
        // While the dot is followed the hand itself is measured: the choice takes effect afterwards.
        if self.ui.screen != screens::Screen::Follow {
            self.hook.post(hook::SET_ON, usize::from(on && !self.ui.without));
        }
    }
}

fn double_click_ms() -> u64 {
    // SAFETY: reads a number Windows keeps at hand.
    u64::from(unsafe { GetDoubleClickTime() })
}

/// Two soft notes, rising for on and falling for off. They are made once and kept: Windows plays from our memory.
fn sound(on: bool) {
    static NOTES: OnceLock<[Vec<u8>; 2]> = OnceLock::new();
    let wav = &NOTES.get_or_init(|| [calm::chime(false), calm::chime(true)])[usize::from(on)];
    // SAFETY: the buffer lives as long as the program, as playing it in the background needs.
    unsafe { PlaySoundW(wav.as_ptr().cast(), null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
}

/// Switches calming from the key, the tray or the button.
pub fn toggle() {
    let heard = with(|a| {
        a.set_on(!a.on);
        a.config.sounds.then_some(a.on)
    });
    if let Some(Some(on)) = heard {
        sound(on);
    }
    tray(NIM_MODIFY);
    screens::refresh_state();
}

/// Takes the on/off key. `false` if another program holds it.
pub fn take_key(window: HWND, vk: u32) -> bool {
    // SAFETY: registers a key for our own window.
    unsafe {
        UnregisterHotKey(window, TOGGLE);
        RegisterHotKey(window, TOGGLE, MOD_NOREPEAT, vk) != 0
    }
}

pub fn drop_key(window: HWND) {
    // SAFETY: as above.
    unsafe { UnregisterHotKey(window, TOGGLE) };
}

fn tray(what: u32) {
    let Some((window, on, language)) = with(|a| (a.window, a.on, a.language())) else { return };
    let w = words(language);
    let tip = format!("{}. {}", w.title, if on { w.on } else { w.off });
    // SAFETY: the structure is filled as described and lives across the call.
    unsafe {
        let mut data: NOTIFYICONDATAW = std::mem::zeroed();
        data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = window;
        data.uID = 1;
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = TRAY;
        data.hIcon = LoadIconW(GetModuleHandleW(null()), ICON);
        for (to, from) in data.szTip.iter_mut().zip(tip.encode_utf16().take(127)) {
            *to = from;
        }
        Shell_NotifyIconW(what, &data);
    }
}

fn tray_menu(window: HWND) {
    let Some((on, language, key)) = with(|a| (a.on, a.language(), a.has_key.then_some(a.config.key))) else { return };
    let w = words(language);
    let switch =
        format!("{}\t{}", if on { w.switch_off } else { w.switch_on }, key.and_then(key_name).unwrap_or_default());
    // SAFETY: the menu is made, shown and destroyed here; the strings live across the calls.
    unsafe {
        let menu = CreatePopupMenu();
        AppendMenuW(menu, MF_STRING, 1, wide(w.open).as_ptr());
        AppendMenuW(menu, MF_STRING, 2, wide(&switch).as_ptr());
        AppendMenuW(menu, MF_STRING, 3, wide(w.quit).as_ptr());
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        SetForegroundWindow(window);
        let chosen = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, window, null());
        DestroyMenu(menu);
        match chosen {
            1 => show(window),
            2 => toggle(),
            3 => quit(window),
            _ => {}
        }
    }
}

pub fn show(window: HWND) {
    // SAFETY: our own window.
    unsafe {
        ShowWindow(window, SW_SHOWNORMAL);
        SetForegroundWindow(window);
    }
    screens::shown();
}

pub fn quit(window: HWND) {
    // SAFETY: our own window.
    unsafe { DestroyWindow(window) };
}

pub fn run() {
    let hidden = std::env::args().any(|a| a == "--hidden");
    let stop = std::env::args().any(|a| a == "--quit");
    // SAFETY: the usual start of a Windows program; strings live across the calls that read them.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let class = wide(CLASS);
        CreateMutexW(null(), 0, wide("Local\\CalmPointer").as_ptr());
        let running = GetLastError() == ERROR_ALREADY_EXISTS;
        if running || stop {
            let other = FindWindowW(class.as_ptr(), null());
            if running && !other.is_null() {
                PostMessageW(other, if stop { WM_DESTROY_PLEASE } else { SHOW }, 0, 0);
            }
            return;
        }

        let controls = INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_BAR_CLASSES | ICC_STANDARD_CLASSES,
        };
        InitCommonControlsEx(&controls);
        let instance = GetModuleHandleW(null());
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(window_proc);
        wc.hInstance = instance;
        wc.lpszClassName = class.as_ptr();
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        wc.hIcon = LoadIconW(instance, ICON);
        RegisterClassW(&wc);
        let window = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("Calm Pointer").as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            400,
            300,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if window.is_null() {
            return;
        }

        let config = store::load();
        let Some(hook) = hook::Hook::start(config.filter(double_click_ms()), window) else {
            let language = config.language.unwrap_or_default();
            complain(window, words(language).refused, words(language).title);
            return;
        };
        APP.with_borrow_mut(|a| {
            *a = Some(App { window, config, on: true, has_key: false, hook, ui: screens::Ui::default() });
        });
        // A file that asks for a key no longer offered counts as a key that cannot be had.
        let has_key = key_name(config.key).is_some() && take_key(window, config.key);
        with(|a| a.has_key = has_key);
        startup::refresh();
        tray(NIM_ADD);
        screens::start(window, config.set_up && has_key, has_key);
        // Started out of sight, it still shows itself if there is something the person has to know.
        if !hidden || !config.set_up || !has_key {
            show(window);
        }
        // Explorer tells every program when it has made the tray anew.
        let remade = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());

        #[cfg(feature = "test-hooks")]
        crate::shots::take_if_asked(window);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == remade {
                tray(NIM_ADD);
            }
            // F10 arrives as a "system" key. With Alt held (bit 29) it is someone's shortcut and left alone.
            let pressed = msg.message == WM_KEYDOWN || msg.message == WM_SYSKEYDOWN && msg.lParam & (1 << 29) == 0;
            if pressed && screens::key_pressed(msg.wParam as u32) {
                continue;
            }
            screens::mouse_seen(&msg);
            // Gives Tab, the arrows and Esc their usual meaning among the controls.
            if IsDialogMessageW(window, &msg) != 0 {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        // Dropping the hook stops its thread.
        APP.with_borrow_mut(|a| *a = None);
    }
}

/// Asks the running program to end.
const WM_DESTROY_PLEASE: u32 = WM_APP + 24;

fn complain(window: HWND, text: &str, title: &str) {
    let (text, title) = (wide(text), wide(title));
    // SAFETY: both strings end in zero and live across the call.
    unsafe { MessageBoxW(window, text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONWARNING) };
}

thread_local! {
    static PAPER: std::cell::Cell<(u32, HBRUSH)> = const { std::cell::Cell::new((0, null_mut())) };
}

fn paper_brush(colour: u32) -> HBRUSH {
    let (old, brush) = PAPER.get();
    if !brush.is_null() && old == colour {
        return brush;
    }
    // SAFETY: the old brush is ours and no longer selected anywhere once a new colour is asked for.
    unsafe {
        if !brush.is_null() {
            DeleteObject(brush);
        }
        let brush = CreateSolidBrush(colour);
        PAPER.set((colour, brush));
        brush
    }
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: every call is on this thread's own window with the values it was given.
    unsafe {
        match message {
            WM_HOTKEY if w == TOGGLE as usize => {
                toggle();
                0
            }
            WM_COMMAND => {
                let (id, code) = ((w & 0xFFFF) as i32, ((w >> 16) & 0xFFFF) as u32);
                if id == IDOK {
                    // Enter presses the button in hand, or else the screen's main one.
                    screens::enter(GetFocus());
                } else if code == BN_CLICKED || id == IDCANCEL {
                    screens::clicked(id);
                }
                0
            }
            WM_HSCROLL => {
                screens::slid(l as HWND);
                0
            }
            WM_TIMER => {
                screens::tick(w);
                0
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
                let c = crate::look::colours();
                SetTextColor(w as HDC, c.ink);
                SetBkColor(w as HDC, c.paper);
                paper_brush(c.paper) as LRESULT
            }
            WM_ERASEBKGND => {
                let mut area = std::mem::zeroed();
                GetClientRect(window, &mut area);
                let brush = paper_brush(crate::look::colours().paper);
                windows_sys::Win32::Graphics::Gdi::FillRect(w as HDC, &area, brush);
                1
            }
            WM_PAINT | WM_PRINTCLIENT => {
                if message == WM_PAINT {
                    let mut paint: PAINTSTRUCT = std::mem::zeroed();
                    let dc = BeginPaint(window, &mut paint);
                    screens::paint(dc);
                    EndPaint(window, &paint);
                } else {
                    screens::paint(w as HDC);
                }
                0
            }
            WM_ACTIVATE => {
                PostMessageW(window, ACTIVATED, w & 0xFFFF, 0);
                DefWindowProcW(window, message, w, l)
            }
            ACTIVATED => {
                screens::activated(w != 0);
                0
            }
            WM_SYSCOLORCHANGE | WM_SETTINGCHANGE => {
                // The double-click time may be what changed.
                with(|a| a.hook.set_settings(a.filter()));
                InvalidateRect(window, null(), 1);
                0
            }
            WM_DPICHANGED => {
                screens::rescale(window);
                0
            }
            WM_QUERYENDSESSION => 1,
            SHOW => {
                show(window);
                0
            }
            TRAY => {
                match (l & 0xFFFF) as u32 {
                    WM_LBUTTONUP => show(window),
                    WM_RBUTTONUP => tray_menu(window),
                    _ => {}
                }
                0
            }
            DROP_HOOK => {
                with(|a| a.hook.post(hook::DROP_HOOK, 0));
                0
            }
            hook::HOOK_LOST => {
                if let Some(language) = with(|a| a.language()) {
                    complain(window, words(language).lost, words(language).title);
                }
                0
            }
            // Closing puts the window away; the calm stays as the button says.
            WM_CLOSE => {
                screens::leave();
                ShowWindow(window, SW_HIDE);
                0
            }
            WM_DESTROY_PLEASE => {
                DestroyWindow(window);
                0
            }
            WM_DESTROY => {
                tray(NIM_DELETE);
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(window, message, w, l),
        }
    }
}
