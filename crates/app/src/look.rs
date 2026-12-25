//! Colours, type and drawing. In high contrast the system's colours win.

use calm::{Language, Point};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{COLORREF, RECT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SPI_GETHIGHCONTRAST, SystemParametersInfoW,
};

use crate::win::wide;

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

#[derive(Clone, Copy)]
pub struct Colours {
    pub paper: COLORREF,
    pub ink: COLORREF,
    pub indigo: COLORREF,
    pub grey: COLORREF,
}

pub fn colours() -> Colours {
    // SAFETY: fills one structure of the size stated; the rest only read numbers.
    unsafe {
        let mut high: HIGHCONTRASTW = std::mem::zeroed();
        high.cbSize = size_of::<HIGHCONTRASTW>() as u32;
        let asked = SystemParametersInfoW(SPI_GETHIGHCONTRAST, high.cbSize, (&raw mut high).cast(), 0);
        if asked != 0 && high.dwFlags & HCF_HIGHCONTRASTON != 0 {
            return Colours {
                paper: GetSysColor(COLOR_WINDOW),
                ink: GetSysColor(COLOR_WINDOWTEXT),
                indigo: GetSysColor(COLOR_HIGHLIGHT),
                grey: GetSysColor(COLOR_GRAYTEXT),
            };
        }
    }
    Colours {
        paper: rgb(0xF6, 0xF2, 0xEA),
        ink: rgb(0x1D, 0x24, 0x33),
        indigo: rgb(0x2B, 0x3F, 0x8C),
        grey: rgb(0x8A, 0x8D, 0x96),
    }
}

/// A font `px` pixels high.
pub fn font(px: i32, bold: bool, language: Language) -> HFONT {
    let face = wide(match language {
        Language::English => "Segoe UI",
        Language::Hindi => "Nirmala UI",
    });
    let weight = if bold { FW_SEMIBOLD } else { FW_NORMAL };
    // SAFETY: the name ends in zero and is copied by Windows.
    unsafe {
        CreateFontW(
            -px,
            0,
            0,
            0,
            weight as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            0,
            face.as_ptr(),
        )
    }
}

/// Whether Windows is set to move things on screen. Someone who has switched that off gets pictures at once.
pub fn animations() -> bool {
    let mut on = 1i32;
    // SAFETY: writes one BOOL.
    let asked = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
    asked == 0 || on != 0
}

/// How many times finer than the screen things are drawn before being shrunk, which smooths their edges.
const FINE: i32 = 3;

pub enum Shape<'a> {
    /// A line through these points, so many pixels wide.
    Line(&'a [Point], f64, COLORREF),
    /// A filled circle.
    Dot(Point, f64, COLORREF),
}

/// Draws the shapes into `area` of `dc`, on paper. Points are in pixels from the area's top left.
///
/// # Safety
/// `dc` must be a device context that may be drawn into.
pub unsafe fn draw(dc: HDC, area: RECT, paper: COLORREF, shapes: &[Shape]) {
    let (w, h) = (area.right - area.left, area.bottom - area.top);
    if w <= 0 || h <= 0 {
        return;
    }
    let at = |p: Point| ((p[0] * f64::from(FINE)) as i32, (p[1] * f64::from(FINE)) as i32);
    // SAFETY: every object made here is taken out of the context and deleted before returning.
    unsafe {
        let fine = CreateCompatibleDC(dc);
        let bitmap = CreateCompatibleBitmap(dc, w * FINE, h * FINE);
        let old_bitmap = SelectObject(fine, bitmap);
        let ground = CreateSolidBrush(paper);
        let whole = RECT { left: 0, top: 0, right: w * FINE, bottom: h * FINE };
        FillRect(fine, &whole, ground);
        DeleteObject(ground);
        for shape in shapes {
            match *shape {
                Shape::Line(points, width, colour) => {
                    let brush = LOGBRUSH { lbStyle: BS_SOLID, lbColor: colour, lbHatch: 0 };
                    let style = PS_GEOMETRIC | PS_SOLID | PS_ENDCAP_ROUND | PS_JOIN_ROUND;
                    let pen = ExtCreatePen(style as u32, (width * f64::from(FINE)) as u32, &brush, 0, null());
                    let old = SelectObject(fine, pen);
                    for (i, &p) in points.iter().enumerate() {
                        let (x, y) = at(p);
                        if i == 0 {
                            MoveToEx(fine, x, y, null_mut());
                        } else {
                            LineTo(fine, x, y);
                        }
                    }
                    SelectObject(fine, old);
                    DeleteObject(pen);
                }
                Shape::Dot(centre, radius, colour) => {
                    let brush = CreateSolidBrush(colour);
                    let old_brush = SelectObject(fine, brush);
                    let old_pen = SelectObject(fine, GetStockObject(NULL_PEN));
                    let ((x, y), r) = (at(centre), (radius * f64::from(FINE)) as i32);
                    Ellipse(fine, x - r, y - r, x + r, y + r);
                    SelectObject(fine, old_brush);
                    SelectObject(fine, old_pen);
                    DeleteObject(brush);
                }
            }
        }
        SetStretchBltMode(dc, HALFTONE);
        SetBrushOrgEx(dc, 0, 0, null_mut());
        StretchBlt(dc, area.left, area.top, w, h, fine, 0, 0, w * FINE, h * FINE, SRCCOPY);
        SelectObject(fine, old_bitmap);
        DeleteObject(bitmap);
        DeleteDC(fine);
    }
}
