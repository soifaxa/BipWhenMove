use crate::region::Region;
use std::cell::RefCell;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreatePen, CreateSolidBrush, DeleteObject, FillRect, GetStockObject, InvalidateRect, Rectangle,
    SelectObject, SetBkMode, SetTextColor, TextOutW, TRANSPARENT, PS_SOLID, NULL_BRUSH,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetClientRect, GetCursorPos, GetSystemMetrics, IDC_CROSS, LWA_ALPHA, LWA_COLORKEY, LoadCursorW,
    MSG, RegisterClassW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN, SW_HIDE, SW_SHOW, SetForegroundWindow, SetLayeredWindowAttributes,
    ShowWindow, TranslateMessage, WM_DESTROY, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_PAINT, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP, GetMessageW,
};
use windows::core::{PCWSTR, w};

const MAGENTA: COLORREF = COLORREF(0x00FF00FF);
const RED: COLORREF = COLORREF(0x004848F4);

thread_local! {
    static SELECTOR: RefCell<SelectorState> = RefCell::new(SelectorState::default());
    static PREVIEW: RefCell<PreviewState> = RefCell::new(PreviewState::default());
}

#[derive(Default)]
struct SelectorState {
    dragging: bool,
    start: POINT,
    current: POINT,
    result: Option<Region>,
    done: bool,
}

#[derive(Default)]
struct PreviewState {
    hwnd: HWND,
}

fn lo_hi(lparam: LPARAM) -> (i32, i32) {
    let value = lparam.0 as u32;
    let x = (value & 0xFFFF) as i16 as i32;
    let y = ((value >> 16) & 0xFFFF) as i16 as i32;
    (x, y)
}

unsafe fn register_class(name: PCWSTR, proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT, background: windows::Win32::Graphics::Gdi::HBRUSH) {
    let instance = GetModuleHandleW(None).unwrap_or_default();
    let class = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(proc),
        hInstance: instance.into(),
        hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(),
        hbrBackground: background,
        lpszClassName: name,
        ..Default::default()
    };
    RegisterClassW(&class);
}

pub unsafe fn create_preview() -> HWND {
    register_class(
        w!("BipWhenMovePreview"),
        preview_proc,
        CreateSolidBrush(MAGENTA),
    );

    let instance = GetModuleHandleW(None).unwrap_or_default();
    let hwnd = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        w!("BipWhenMovePreview"),
        w!("Last known zone"),
        WS_POPUP,
        0,
        0,
        10,
        10,
        None,
        None,
        Some(instance.into()),
        None,
    )
    .unwrap_or_default();

    let _ = SetLayeredWindowAttributes(hwnd, MAGENTA, 0, LWA_COLORKEY);
    PREVIEW.with(|state| state.borrow_mut().hwnd = hwnd);
    hwnd
}

pub unsafe fn show_preview(region: Region) {
    let hwnd = PREVIEW.with(|state| state.borrow().hwnd);
    if hwnd.is_invalid() || !region.is_valid() {
        return;
    }
    let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
        hwnd,
        Some(windows::Win32::UI::WindowsAndMessaging::HWND_TOPMOST),
        region.left,
        region.top,
        region.width.max(2),
        region.height.max(2),
        windows::Win32::UI::WindowsAndMessaging::SWP_SHOWWINDOW
            | windows::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE,
    );
    let _ = InvalidateRect(Some(hwnd), None, true);
}

pub unsafe fn hide_preview() {
    let hwnd = PREVIEW.with(|state| state.borrow().hwnd);
    if !hwnd.is_invalid() {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
}

pub unsafe fn destroy_preview() {
    let hwnd = PREVIEW.with(|state| state.borrow().hwnd);
    if !hwnd.is_invalid() {
        let _ = DestroyWindow(hwnd);
        PREVIEW.with(|state| state.borrow_mut().hwnd = HWND::default());
    }
}

pub unsafe fn select_region() -> Option<Region> {
    register_class(
        w!("BipWhenMoveSelector"),
        selector_proc,
        CreateSolidBrush(COLORREF(0x00000000)),
    );

    let left = GetSystemMetrics(SM_XVIRTUALSCREEN);
    let top = GetSystemMetrics(SM_YVIRTUALSCREEN);
    let width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
    let height = GetSystemMetrics(SM_CYVIRTUALSCREEN);

    let instance = GetModuleHandleW(None).unwrap_or_default();
    let hwnd = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        w!("BipWhenMoveSelector"),
        w!("Select a zone"),
        WS_POPUP,
        left,
        top,
        width,
        height,
        None,
        None,
        Some(instance.into()),
        None,
    )
    .ok()?;

    let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 64, LWA_ALPHA);
    SELECTOR.with(|state| {
        *state.borrow_mut() = SelectorState::default();
    });

    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);

    let mut msg = MSG::default();
    loop {
        if SELECTOR.with(|state| state.borrow().done) {
            break;
        }
        if !GetMessageW(&mut msg, None, 0, 0).as_bool() {
            break;
        }
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }

    let result = SELECTOR.with(|state| state.borrow().result);
    if !hwnd.is_invalid() {
        let _ = DestroyWindow(hwnd);
    }
    result
}

unsafe extern "system" fn selector_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_LBUTTONDOWN => {
            let (x, y) = lo_hi(lparam);
            SELECTOR.with(|state| {
                let mut state = state.borrow_mut();
                state.dragging = true;
                state.start = POINT { x, y };
                state.current = POINT { x, y };
            });
            SetCapture(hwnd);
            let _ = InvalidateRect(Some(hwnd), None, true);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let dragging = SELECTOR.with(|state| state.borrow().dragging);
            if dragging {
                let (x, y) = lo_hi(lparam);
                SELECTOR.with(|state| state.borrow_mut().current = POINT { x, y });
                let _ = InvalidateRect(Some(hwnd), None, true);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            let region = SELECTOR.with(|state| {
                let mut state = state.borrow_mut();
                state.dragging = false;
                let (x, y) = lo_hi(lparam);
                state.current = POINT { x, y };
                let left = state.start.x.min(state.current.x);
                let top = state.start.y.min(state.current.y);
                let width = (state.start.x - state.current.x).abs();
                let height = (state.start.y - state.current.y).abs();
                if width < 2 || height < 2 {
                    return None;
                }
                let mut origin = POINT { x: left, y: top };
                let _ = windows::Win32::Graphics::Gdi::ClientToScreen(hwnd, &mut origin);
                Some(Region {
                    left: origin.x,
                    top: origin.y,
                    width,
                    height,
                })
            });
            if let Some(region) = region {
                SELECTOR.with(|state| {
                    let mut state = state.borrow_mut();
                    state.result = Some(region);
                    state.done = true;
                });
            } else {
                let _ = InvalidateRect(Some(hwnd), None, true);
            }
            LRESULT(0)
        }
        WM_KEYDOWN if wparam.0 as u16 == VK_ESCAPE.0 => {
            SELECTOR.with(|state| {
                let mut state = state.borrow_mut();
                state.result = None;
                state.done = true;
            });
            LRESULT(0)
        }
        WM_PAINT => {
            paint_selector(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => LRESULT(0),
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn paint_selector(hwnd: HWND) {
    let mut ps = windows::Win32::Graphics::Gdi::PAINTSTRUCT::default();
    let hdc = windows::Win32::Graphics::Gdi::BeginPaint(hwnd, &mut ps);
    let mut rect = RECT::default();
    let _ = GetClientRect(hwnd, &mut rect);
    let brush = CreateSolidBrush(COLORREF(0x001E1612));
    FillRect(hdc, &rect, brush);
    let _ = DeleteObject(brush.into());

    let banner = RECT {
        left: 16,
        top: 16,
        right: 430,
        bottom: 58,
    };
    let banner_brush = CreateSolidBrush(COLORREF(0x002A2218));
    FillRect(hdc, &banner, banner_brush);
    let _ = DeleteObject(banner_brush.into());

    let draw = SELECTOR.with(|state| {
        let state = state.borrow();
        if state.dragging || state.start.x != 0 || state.start.y != 0 {
            Some((state.start, state.current))
        } else {
            None
        }
    });

    if let Some((start, current)) = draw {
        let pen = CreatePen(PS_SOLID, 3, RED);
        let old_pen = SelectObject(hdc, pen.into());
        let old_brush = SelectObject(hdc, GetStockObject(NULL_BRUSH));
        let _ = Rectangle(
            hdc,
            start.x.min(current.x),
            start.y.min(current.y),
            start.x.max(current.x),
            start.y.max(current.y),
        );
        SelectObject(hdc, old_brush);
        SelectObject(hdc, old_pen);
        let _ = DeleteObject(pen.into());
    }

    let _ = SetBkMode(hdc, TRANSPARENT);
    let _ = SetTextColor(hdc, COLORREF(0x00FFFFFF));
    let hint: Vec<u16> = "Drag to select a zone. Esc to cancel."
        .encode_utf16()
        .collect();
    let _ = TextOutW(hdc, 28, 28, &hint);
    let _ = windows::Win32::Graphics::Gdi::EndPaint(hwnd, &ps);
}

unsafe extern "system" fn preview_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint_preview(hwnd);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn paint_preview(hwnd: HWND) {
    let mut ps = windows::Win32::Graphics::Gdi::PAINTSTRUCT::default();
    let hdc = windows::Win32::Graphics::Gdi::BeginPaint(hwnd, &mut ps);
    let mut rect = RECT::default();
    let _ = GetClientRect(hwnd, &mut rect);

    let bg = CreateSolidBrush(MAGENTA);
    FillRect(hdc, &rect, bg);
    let _ = DeleteObject(bg.into());

    let pen = CreatePen(PS_SOLID, 4, RED);
    let old_pen = SelectObject(hdc, pen.into());
    let old_brush = SelectObject(hdc, GetStockObject(NULL_BRUSH));
    let _ = Rectangle(hdc, 2, 2, rect.right - 2, rect.bottom - 2);
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    let _ = DeleteObject(pen.into());

    let label_bg = CreateSolidBrush(COLORREF(0x001E1612));
    let label_rect = RECT {
        left: 6,
        top: 6,
        right: 150,
        bottom: 28,
    };
    FillRect(hdc, &label_rect, label_bg);
    let _ = DeleteObject(label_bg.into());

    let _ = SetBkMode(hdc, TRANSPARENT);
    let _ = SetTextColor(hdc, RED);
    let label: Vec<u16> = "Last known zone".encode_utf16().collect();
    let _ = TextOutW(hdc, 10, 8, &label);
    let _ = windows::Win32::Graphics::Gdi::EndPaint(hwnd, &ps);
}

#[allow(dead_code)]
unsafe fn _cursor_keepalive() {
    let _ = GetCursorPos;
}
