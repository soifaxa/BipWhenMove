use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::{
    CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, FillRect, GetStockObject, RoundRect,
    SelectObject, SetBkMode, SetTextColor, DT_CENTER, DT_END_ELLIPSIS, DT_SINGLELINE, DT_VCENTER,
    HBRUSH, HDC, HFONT, NULL_BRUSH, PS_SOLID, TRANSPARENT,
};

pub fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16))
}

pub const BG: fn() -> COLORREF = || rgb(18, 22, 30);
pub const HEADER: fn() -> COLORREF = || rgb(24, 30, 42);
pub const CARD: fn() -> COLORREF = || rgb(30, 38, 52);
pub const CARD_BORDER: fn() -> COLORREF = || rgb(48, 58, 76);
pub const TEXT: fn() -> COLORREF = || rgb(236, 240, 246);
pub const MUTED: fn() -> COLORREF = || rgb(154, 164, 180);
pub const ACCENT: fn() -> COLORREF = || rgb(232, 72, 72);
pub const ACCENT_HOVER: fn() -> COLORREF = || rgb(244, 96, 96);
pub const ACCENT_PRESS: fn() -> COLORREF = || rgb(196, 52, 52);
pub const BTN: fn() -> COLORREF = || rgb(38, 47, 64);
pub const BTN_HOVER: fn() -> COLORREF = || rgb(50, 62, 84);
pub const BTN_PRESS: fn() -> COLORREF = || rgb(32, 40, 54);
pub const BTN_DISABLED: fn() -> COLORREF = || rgb(28, 34, 46);
pub const DISABLED_TEXT: fn() -> COLORREF = || rgb(110, 120, 136);
pub const IDLE: fn() -> COLORREF = || rgb(154, 164, 180);
pub const DETECTING: fn() -> COLORREF = || rgb(61, 220, 151);
pub const PAUSED: fn() -> COLORREF = || rgb(240, 180, 41);

pub unsafe fn fill(hdc: HDC, rect: &RECT, color: COLORREF) {
    let brush = CreateSolidBrush(color);
    FillRect(hdc, rect, brush);
    let _ = DeleteObject(brush.into());
}

pub unsafe fn round_fill(hdc: HDC, rect: RECT, radius: i32, fill: COLORREF, border: COLORREF) {
    let brush = CreateSolidBrush(fill);
    let pen = CreatePen(PS_SOLID, 1, border);
    let old_brush = SelectObject(hdc, brush.into());
    let old_pen = SelectObject(hdc, pen.into());
    let _ = RoundRect(hdc, rect.left, rect.top, rect.right, rect.bottom, radius, radius);
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    let _ = DeleteObject(brush.into());
    let _ = DeleteObject(pen.into());
}

pub unsafe fn draw_label(hdc: HDC, text: &str, mut rect: RECT, color: COLORREF, font: HFONT) {
    let old = SelectObject(hdc, font.into());
    let _ = SetBkMode(hdc, TRANSPARENT);
    let _ = SetTextColor(hdc, color);
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    let _ = DrawTextW(
        hdc,
        &mut wide,
        &mut rect,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
    SelectObject(hdc, old);
}

pub unsafe fn solid_brush(color: COLORREF) -> HBRUSH {
    CreateSolidBrush(color)
}

#[allow(dead_code)]
unsafe fn _stock() {
    let _ = GetStockObject(NULL_BRUSH);
}
