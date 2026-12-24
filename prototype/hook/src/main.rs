//! What a low-level mouse hook gives us, tried under Wine. `hook` halves every movement; `pos` prints the pointer;
//! `send dx dy` moves the mouse as a program would.
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use windows_sys::Win32::{Foundation::*, System::LibraryLoader::GetModuleHandleW, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

static CALLS: AtomicU32 = AtomicU32::new(0);

fn pos() -> POINT { let mut p = POINT { x: 0, y: 0 }; unsafe { GetCursorPos(&mut p) }; p }

unsafe extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code >= 0 && w as u32 == WM_MOUSEMOVE {
            let e = &*(l as *const MSLLHOOKSTRUCT);
            let p = pos();
            let n = CALLS.fetch_add(1, Relaxed);
            println!("{n}: wants {},{} is at {},{} flags {} time {}", e.pt.x, e.pt.y, p.x, p.y, e.flags, e.time);
            SetCursorPos(p.x + (e.pt.x - p.x) / 2, p.y + (e.pt.y - p.y) / 2);
            return 1;
        }
        CallNextHookEx(std::ptr::null_mut(), code, w, l)
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(String::as_str) {
        Some("pos") => { let p = pos(); println!("{},{}", p.x, p.y); }
        Some("send") => unsafe {
            let mut i: INPUT = std::mem::zeroed();
            i.r#type = INPUT_MOUSE;
            i.Anonymous.mi = MOUSEINPUT { dx: a[2].parse().unwrap(), dy: a[3].parse().unwrap(), mouseData: 0, dwFlags: MOUSEEVENTF_MOVE, time: 0, dwExtraInfo: 0 };
            println!("sent {}", SendInput(1, &i, size_of::<INPUT>() as i32));
        },
        _ => unsafe {
            let h = SetWindowsHookExW(WH_MOUSE_LL, Some(hook), GetModuleHandleW(std::ptr::null()), 0);
            println!("hook {}", !h.is_null());
            let mut m: MSG = std::mem::zeroed();
            while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {}
        },
    }
}
