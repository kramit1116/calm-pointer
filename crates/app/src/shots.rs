//! For the checks only: `CALM_SHOTS=dir` makes a picture of every screen, then ends the program.

use crate::screens::{self, Screen};
use crate::win::{self, with};
use calm::{Point, setup};
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// A hand following the dot, shaking 9 px five times a second.
fn made_up_follow(scale: f64) -> Vec<(u64, Point)> {
    (0..setup::FOLLOW_MS / 8)
        .map(|i| {
            let t = i * 8;
            let d = setup::dot(t);
            let p = std::f64::consts::TAU * 5.0 * t as f64 / 1000.0;
            let at =
                [d[0] * 250.0 * scale + 9.0 * scale * p.sin(), d[1] * 150.0 * scale + 7.0 * scale * (p + 1.0).sin()];
            (t, at)
        })
        .collect()
}

pub fn take_if_asked(window: HWND) {
    let Some(dir) = std::env::var_os("CALM_SHOTS") else { return };
    let dir = std::path::PathBuf::from(dir);
    let _ = std::fs::create_dir_all(&dir);
    with(|a| {
        let scale = a.ui.scale;
        screens::study(a, &made_up_follow(scale), scale);
        a.ui.still_clock = 3300;
        a.ui.still = true;
    });
    win::show(window);
    // SAFETY: keeps our window above everything while the pictures are taken.
    unsafe { SetWindowPos(window, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOSIZE) };
    for (screen, name) in [
        (Screen::Main, "main"),
        (Screen::Intro, "intro"),
        (Screen::Follow, "follow"),
        (Screen::Thread, "thread"),
        (Screen::Try, "try"),
        (Screen::Key, "key"),
        (Screen::Learn, "learn"),
    ] {
        screens::go(screen);
        if screen == Screen::Try {
            // A hand shaking round a pointer that stands still.
            with(|a| {
                a.ui.trail = (0..96)
                    .map(|i| {
                        let p = f64::from(i) * 0.5;
                        let hand = ((11.0 * p.sin() + 3.0 * (p * 0.13).sin()) as i32, (8.0 * (p + 1.3).sin()) as i32);
                        (hand, (0, 0))
                    })
                    .collect();
            });
        }
        pump();
        if let Some(bmp) = picture(window) {
            let _ = std::fs::write(dir.join(format!("{name}.bmp")), bmp);
        }
    }
    win::quit(window);
}

fn pump() {
    for _ in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        // SAFETY: an ordinary message loop step.
        unsafe {
            let mut m: MSG = std::mem::zeroed();
            while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }
}

/// The window's inside as a 24-bit BMP file.
fn picture(window: HWND) -> Option<Vec<u8>> {
    // SAFETY: a bitmap of the window's size is made, painted into, copied out and deleted.
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(window, &mut r);
        let (w, h) = (r.right, r.bottom);
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(dc, bitmap);
        // Copied from the screen, so that the controls are in it as a person sees them.
        let mut at = POINT { x: 0, y: 0 };
        ClientToScreen(window, &mut at);
        let drawn = BitBlt(dc, 0, 0, w, h, screen, at.x, at.y, SRCCOPY);
        SelectObject(dc, old);
        let row = (w as usize * 3).div_ceil(4) * 4;
        let mut pixels = vec![0u8; row * h as usize];
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: h,
            biPlanes: 1,
            biBitCount: 24,
            ..std::mem::zeroed()
        };
        let got = GetDIBits(dc, bitmap, 0, h as u32, pixels.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS);
        DeleteObject(bitmap);
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
        if drawn == 0 || got == 0 {
            return None;
        }
        let mut file = b"BM".to_vec();
        file.extend((54 + pixels.len() as u32).to_le_bytes());
        file.extend([0; 4]);
        file.extend(54u32.to_le_bytes());
        for v in [40u32, w as u32, h as u32] {
            file.extend(v.to_le_bytes());
        }
        file.extend(1u16.to_le_bytes());
        file.extend(24u16.to_le_bytes());
        file.extend([0; 24]);
        file.extend(pixels);
        Some(file)
    }
}
