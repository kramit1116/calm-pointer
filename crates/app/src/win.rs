//! The program around the hook: one instance, the on/off key, and the main window (not yet drawn).

use crate::{hook, store};
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MOD_NOREPEAT, RegisterHotKey};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: &str = "CalmPointerMain";
/// Another start of the program asks this one to show itself.
const SHOW: u32 = WM_APP + 21;
/// For the checks: passed on to the hook thread.
const DROP_HOOK: u32 = WM_APP + 22;
const TOGGLE: i32 = 1;

struct App {
    hook: hook::Hook,
    on: bool,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub fn run() {
    // SAFETY: the usual start of a Windows program; strings live across the calls that read them.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let class = wide(CLASS);
        let name = wide("Local\\CalmPointer");
        CreateMutexW(null(), 0, name.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let other = FindWindowW(class.as_ptr(), null());
            if !other.is_null() {
                PostMessageW(other, SHOW, 0, 0);
            }
            return;
        }

        let instance = GetModuleHandleW(null());
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(window_proc);
        wc.hInstance = instance;
        wc.lpszClassName = class.as_ptr();
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        RegisterClassW(&wc);
        let title = wide("Calm Pointer");
        let window = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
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
        let Some(hook) = hook::Hook::start(config.filter(), window) else {
            complain(window, "Windows did not let Calm Pointer reach the mouse.");
            return;
        };
        APP.with_borrow_mut(|a| *a = Some(App { hook, on: true }));
        if RegisterHotKey(window, TOGGLE, MOD_NOREPEAT, config.key) == 0 {
            complain(window, "Another program uses the on and off key.");
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        // Dropping the hook stops its thread.
        APP.with_borrow_mut(|a| *a = None);
    }
}

fn complain(window: HWND, text: &str) {
    let (text, title) = (wide(text), wide("Calm Pointer"));
    // SAFETY: both strings end in zero and live across the call.
    unsafe { MessageBoxW(window, text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONWARNING) };
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: every call is on this thread's own window with the values it was given.
    unsafe {
        match message {
            WM_HOTKEY if w == TOGGLE as usize => {
                APP.with_borrow_mut(|a| {
                    if let Some(a) = a {
                        a.on = !a.on;
                        a.hook.post(hook::SET_ON, usize::from(a.on));
                    }
                });
                0
            }
            SHOW => {
                ShowWindow(window, SW_SHOWNORMAL);
                SetForegroundWindow(window);
                0
            }
            DROP_HOOK => {
                APP.with_borrow(|a| {
                    if let Some(a) = a {
                        a.hook.post(hook::DROP_HOOK, 0);
                    }
                });
                0
            }
            hook::HOOK_LOST => {
                complain(window, "Windows keeps taking the mouse away from Calm Pointer. Please start it again.");
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(window, message, w, l),
        }
    }
}
