#![windows_subsystem = "windows"]

mod capture;
mod detector;
mod overlay;
mod region;
mod theme;

use detector::{Detector, DetectorConfig};
use overlay::{create_preview, destroy_preview, hide_preview, select_region, show_preview};
use region::{Region, load_last_zone, save_last_zone};
use std::cell::{Cell, RefCell};
use std::env;
use std::time::Duration;
use theme::{
    draw_label, fill, rgb, round_fill, solid_brush, ACCENT, ACCENT_HOVER, ACCENT_PRESS, BG, BTN,
    BTN_DISABLED, BTN_HOVER, BTN_PRESS, CARD, CARD_BORDER, DETECTING, DISABLED_TEXT, HEADER, IDLE,
    MUTED, PAUSED, TEXT,
};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, DeleteObject, EndPaint, InvalidateRect, SelectObject, SetBkMode,
    SetTextColor, DEFAULT_CHARSET, FW_BOLD, FW_NORMAL, FW_SEMIBOLD, HBRUSH, HDC, HFONT, PAINTSTRUCT,
    TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_DISABLED, ODS_SELECTED};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, IsWindowEnabled, SetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_N,
    VK_P, VK_U,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetMessageW,
    GetWindowLongPtrW, GetWindowTextW, IDC_ARROW, LoadCursorW, LoadIconW, MB_ICONERROR, MB_OK, MSG,
    MessageBoxW, PostQuitMessage, RegisterClassW, SW_HIDE, SW_SHOW, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, SendMessageW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos,
    SetWindowTextW, ShowWindow, BM_SETSTYLE, BS_OWNERDRAW, CS_HREDRAW,
    CS_VREDRAW, GWLP_WNDPROC, HWND_TOPMOST, ICON_BIG, ICON_SMALL, WM_COMMAND, WM_CTLCOLORSTATIC,
    WM_DESTROY, WM_DRAWITEM, WM_ERASEBKGND, WM_KEYDOWN, WM_MOUSEMOVE, WM_PAINT, WM_SETFONT,
    WM_SETICON, WNDCLASSW, WS_CAPTION, WS_CHILD, WS_EX_TOPMOST, WS_MINIMIZEBOX, WS_OVERLAPPED,
    WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};
use windows::core::{PCWSTR, w};

const ID_NEW: isize = 1001;
const ID_LAST: isize = 1002;
const ID_PAUSE: isize = 1003;
const WM_MOUSELEAVE: u32 = 0x02A3;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static LAST_ZONE: Cell<Option<Region>> = const { Cell::new(None) };
    static SELECTING: Cell<bool> = const { Cell::new(false) };
    static TRACKING_LEAVE: Cell<bool> = const { Cell::new(false) };
    static HOVER_ID: Cell<isize> = const { Cell::new(0) };
    static STATUS_COLOR: Cell<u32> = const { Cell::new(0x00B4A49A) };
    static BTN_NEW_PROC: Cell<isize> = const { Cell::new(0) };
    static BTN_LAST_PROC: Cell<isize> = const { Cell::new(0) };
    static BTN_PAUSE_PROC: Cell<isize> = const { Cell::new(0) };
    static BG_BRUSH: Cell<isize> = const { Cell::new(0) };
    static HEADER_BRUSH: Cell<isize> = const { Cell::new(0) };
    static CARD_BRUSH: Cell<isize> = const { Cell::new(0) };
}

struct App {
    hwnd: HWND,
    title: HWND,
    subtitle: HWND,
    status: HWND,
    zone: HWND,
    message: HWND,
    footer: HWND,
    btn_new: HWND,
    btn_last: HWND,
    btn_pause: HWND,
    last_zone: Option<Region>,
    current_zone: Option<Region>,
    selecting: bool,
    detector: Detector,
}

struct Fonts {
    title: HFONT,
    subtitle: HFONT,
    body: HFONT,
    button: HFONT,
}

fn parse_args() -> DetectorConfig {
    let mut config = DetectorConfig::default();
    let args: Vec<String> = env::args().collect();
    if let Some(value) = args.get(1).and_then(|v| v.parse::<f32>().ok()) {
        config.sensitivity = value;
    }
    if let Some(value) = args.get(2).and_then(|v| v.parse::<f32>().ok()) {
        config.interval = Duration::from_secs_f32(value.max(0.01));
    }
    if let Some(value) = args.get(3).and_then(|v| v.parse::<f32>().ok()) {
        config.cooldown = Duration::from_secs_f32(value.max(0.0));
    }
    config
}

fn set_text(hwnd: HWND, text: &str) {
    let mut wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let _ = SetWindowTextW(hwnd, PCWSTR(wide.as_mut_ptr()));
        let _ = InvalidateRect(Some(hwnd), None, true);
    }
}

fn show_error(text: &str) {
    let mut wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let _ = MessageBoxW(
            None,
            PCWSTR(wide.as_mut_ptr()),
            w!("BipWhenMove"),
            MB_OK | MB_ICONERROR,
        );
    }
}

fn with_app<F, R>(f: F) -> Option<R>
where
    F: FnOnce(&mut App) -> R,
{
    APP.with(|slot| {
        let mut slot = slot.try_borrow_mut().ok()?;
        slot.as_mut().map(f)
    })
}

fn refresh_ui() {
    with_app(|app| unsafe {
        if app.current_zone.is_none() {
            STATUS_COLOR.with(|cell| cell.set(IDLE().0));
            set_text(app.status, "Idle");
            set_text(app.zone, "Current zone: none");
        } else if app.detector.paused() {
            STATUS_COLOR.with(|cell| cell.set(PAUSED().0));
            set_text(app.status, "Paused");
            if let Some(zone) = app.current_zone {
                set_text(app.zone, &format!("Current zone: {}", zone.label()));
            }
        } else {
            STATUS_COLOR.with(|cell| cell.set(DETECTING().0));
            set_text(app.status, "Detecting");
            if let Some(zone) = app.current_zone {
                set_text(app.zone, &format!("Current zone: {}", zone.label()));
            }
        }

        LAST_ZONE.with(|cell| cell.set(app.last_zone));
        match app.last_zone {
            Some(zone) => {
                set_text(
                    app.btn_last,
                    &format!("[U]  Use last known zone  ·  {}", zone.label()),
                );
                let _ = EnableWindow(app.btn_last, true);
            }
            None => {
                set_text(app.btn_last, "[U]  Use last known zone");
                let _ = EnableWindow(app.btn_last, false);
            }
        }
        let _ = InvalidateRect(Some(app.btn_new), None, true);
        let _ = InvalidateRect(Some(app.btn_pause), None, true);
        let _ = InvalidateRect(Some(app.hwnd), None, true);
    });
}

fn apply_zone(region: Region, source: &str) {
    with_app(|app| {
        app.current_zone = Some(region);
        app.last_zone = Some(region);
        let _ = save_last_zone(region);
        app.detector.start(region);
        set_text(app.message, source);
    });
    refresh_ui();
}

fn select_new_zone() {
    let (hwnd, had_zone, was_paused) = match with_app(|app| {
        if app.selecting {
            return None;
        }
        app.selecting = true;
        SELECTING.with(|cell| cell.set(true));
        unsafe { hide_preview() };
        let had_zone = app.current_zone.is_some();
        let was_paused = app.detector.paused();
        if had_zone {
            app.detector.set_paused(true);
        }
        Some((app.hwnd, had_zone, was_paused))
    })
    .flatten()
    {
        Some(values) => values,
        None => return,
    };

    refresh_ui();
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }

    let selected = unsafe { select_region() };

    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
    }

    match selected {
        Some(region) => apply_zone(region, "New zone selected"),
        None => {
            with_app(|app| {
                if had_zone && !was_paused {
                    app.detector.set_paused(false);
                }
                set_text(app.message, "Zone selection cancelled.");
            });
            refresh_ui();
        }
    }

    with_app(|app| app.selecting = false);
    SELECTING.with(|cell| cell.set(false));
}

fn use_last_zone() {
    unsafe { hide_preview() };
    let last = with_app(|app| app.last_zone).flatten();
    match last {
        Some(region) => apply_zone(region, "Using last known zone"),
        None => {
            with_app(|app| set_text(app.message, "No last known zone is available."));
        }
    }
}

fn toggle_pause() {
    let has_zone = with_app(|app| app.current_zone.is_some()).unwrap_or(false);
    if !has_zone {
        with_app(|app| set_text(app.message, "Select a zone before pausing detection."));
        return;
    }
    let paused = with_app(|app| app.detector.toggle_pause()).unwrap_or(true);
    with_app(|app| {
        if paused {
            set_text(app.message, "Detection paused.");
        } else {
            set_text(app.message, "Detection resumed.");
        }
    });
    refresh_ui();
}

unsafe fn create_child(
    parent: HWND,
    class: PCWSTR,
    text: PCWSTR,
    style_extra: windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    id: isize,
    font: HFONT,
) -> HWND {
    let instance = GetModuleHandleW(None).unwrap_or_default();
    let hwnd = CreateWindowExW(
        Default::default(),
        class,
        text,
        WS_CHILD | WS_VISIBLE | style_extra,
        x,
        y,
        w,
        h,
        Some(parent),
        Some(windows::Win32::UI::WindowsAndMessaging::HMENU(id as *mut _)),
        Some(instance.into()),
        None,
    )
    .unwrap_or_default();
    SendMessageW(
        hwnd,
        WM_SETFONT,
        Some(WPARAM(font.0 as usize)),
        Some(LPARAM(1)),
    );
    hwnd
}

unsafe fn subclass_button(hwnd: HWND, proc_slot: &'static std::thread::LocalKey<Cell<isize>>) {
    let prev = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, button_proc as *const () as isize);
    proc_slot.with(|cell| cell.set(prev));
}

fn button_id(hwnd: HWND) -> isize {
    with_app(|app| {
        if hwnd == app.btn_new {
            ID_NEW
        } else if hwnd == app.btn_last {
            ID_LAST
        } else if hwnd == app.btn_pause {
            ID_PAUSE
        } else {
            0
        }
    })
    .unwrap_or(0)
}

fn prev_proc_for(hwnd: HWND) -> isize {
    match button_id(hwnd) {
        ID_NEW => BTN_NEW_PROC.with(|cell| cell.get()),
        ID_LAST => BTN_LAST_PROC.with(|cell| cell.get()),
        ID_PAUSE => BTN_PAUSE_PROC.with(|cell| cell.get()),
        _ => 0,
    }
}

unsafe extern "system" fn button_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let id = button_id(hwnd);
    match msg {
        WM_MOUSEMOVE => {
            if !TRACKING_LEAVE.with(|cell| cell.get()) || HOVER_ID.with(|cell| cell.get()) != id {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut track);
                TRACKING_LEAVE.with(|cell| cell.set(true));
            }
            if HOVER_ID.with(|cell| cell.get()) != id {
                HOVER_ID.with(|cell| cell.set(id));
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            if id == ID_LAST && !SELECTING.with(|cell| cell.get()) {
                if let Some(zone) = LAST_ZONE.with(|cell| cell.get()) {
                    show_preview(zone);
                }
            }
        }
        WM_MOUSELEAVE => {
            TRACKING_LEAVE.with(|cell| cell.set(false));
            if HOVER_ID.with(|cell| cell.get()) == id {
                HOVER_ID.with(|cell| cell.set(0));
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            if id == ID_LAST {
                hide_preview();
            }
        }
        _ => {}
    }

    let prev = prev_proc_for(hwnd);
    if prev == 0 {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    } else {
        CallWindowProcW(Some(std::mem::transmute(prev)), hwnd, msg, wparam, lparam)
    }
}

unsafe fn paint_window(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut rect = RECT::default();
    let _ = GetClientRect(hwnd, &mut rect);

    fill(hdc, &rect, BG());
    fill(
        hdc,
        &RECT {
            left: 0,
            top: 0,
            right: rect.right,
            bottom: 86,
        },
        HEADER(),
    );
    fill(
        hdc,
        &RECT {
            left: 0,
            top: 86,
            right: rect.right,
            bottom: 89,
        },
        ACCENT(),
    );
    round_fill(
        hdc,
        RECT {
            left: 20,
            top: 108,
            right: rect.right - 20,
            bottom: 222,
        },
        16,
        CARD(),
        CARD_BORDER(),
    );

    let _ = EndPaint(hwnd, &ps);
}

unsafe fn draw_button(dis: &DRAWITEMSTRUCT, font: HFONT) {
    let id = dis.CtlID as isize;
    let hovered = HOVER_ID.with(|cell| cell.get()) == id;
    let pressed = dis.itemState.0 & ODS_SELECTED.0 != 0;
    let disabled = dis.itemState.0 & ODS_DISABLED.0 != 0 || !IsWindowEnabled(dis.hwndItem).as_bool();
    let primary = id == ID_NEW;

    fill(dis.hDC, &dis.rcItem, BG());

    let (fill_color, text_color, border) = if disabled {
        (BTN_DISABLED(), DISABLED_TEXT(), CARD_BORDER())
    } else if primary {
        let fill = if pressed {
            ACCENT_PRESS()
        } else if hovered {
            ACCENT_HOVER()
        } else {
            ACCENT()
        };
        (fill, rgb(255, 255, 255), fill)
    } else {
        let fill = if pressed {
            BTN_PRESS()
        } else if hovered {
            BTN_HOVER()
        } else {
            BTN()
        };
        (fill, TEXT(), CARD_BORDER())
    };

    let mut rect = dis.rcItem;
    rect.left += 1;
    rect.top += 1;
    rect.right -= 1;
    rect.bottom -= 1;
    round_fill(dis.hDC, rect, 14, fill_color, border);

    let mut text = [0u16; 256];
    let len = GetWindowTextW(dis.hwndItem, &mut text).max(0) as usize;
    let label = String::from_utf16_lossy(&text[..len]);
    draw_label(dis.hDC, &label, rect, text_color, font);
}

unsafe fn build_ui(hwnd: HWND, fonts: &Fonts) {
    let title = create_child(
        hwnd,
        w!("STATIC"),
        w!("BipWhenMove"),
        Default::default(),
        24,
        16,
        300,
        30,
        0,
        fonts.title,
    );
    let subtitle = create_child(
        hwnd,
        w!("STATIC"),
        w!("Beep when motion is detected in a selected area"),
        Default::default(),
        24,
        48,
        440,
        22,
        0,
        fonts.subtitle,
    );
    let status = create_child(
        hwnd,
        w!("STATIC"),
        w!("Idle"),
        Default::default(),
        40,
        122,
        200,
        24,
        0,
        fonts.button,
    );
    let zone = create_child(
        hwnd,
        w!("STATIC"),
        w!("Current zone: none"),
        Default::default(),
        40,
        148,
        420,
        22,
        0,
        fonts.body,
    );
    let message = create_child(
        hwnd,
        w!("STATIC"),
        w!("Choose a zone to start detection."),
        Default::default(),
        40,
        174,
        420,
        28,
        0,
        fonts.body,
    );

    let owner = windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
        WS_TABSTOP.0 | BS_OWNERDRAW as u32,
    );
    let btn_new = create_child(
        hwnd,
        w!("BUTTON"),
        w!("[N]  Select a new zone"),
        owner,
        20,
        232,
        460,
        42,
        ID_NEW,
        fonts.button,
    );
    let btn_last = create_child(
        hwnd,
        w!("BUTTON"),
        w!("[U]  Use last known zone"),
        owner,
        20,
        284,
        460,
        42,
        ID_LAST,
        fonts.button,
    );
    let btn_pause = create_child(
        hwnd,
        w!("BUTTON"),
        w!("[P]  Pause / Resume detection"),
        owner,
        20,
        336,
        460,
        42,
        ID_PAUSE,
        fonts.button,
    );
    let footer = create_child(
        hwnd,
        w!("STATIC"),
        w!("Shortcuts:  N new zone    U last zone    P pause / resume"),
        Default::default(),
        24,
        394,
        450,
        20,
        0,
        fonts.subtitle,
    );

    subclass_button(btn_new, &BTN_NEW_PROC);
    subclass_button(btn_last, &BTN_LAST_PROC);
    subclass_button(btn_pause, &BTN_PAUSE_PROC);
    LAST_ZONE.with(|cell| cell.set(load_last_zone()));
    let _ = EnableWindow(btn_last, false);

    let last_zone = load_last_zone();
    APP.with(|slot| {
        *slot.borrow_mut() = Some(App {
            hwnd,
            title,
            subtitle,
            status,
            zone,
            message,
            footer,
            btn_new,
            btn_last,
            btn_pause,
            last_zone,
            current_zone: None,
            selecting: false,
            detector: Detector::new(parse_args()),
        });
    });
    refresh_ui();
}

unsafe extern "system" fn main_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            paint_window(hwnd);
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC => {
            let hdc = HDC(wparam.0 as *mut _);
            let _ = SetBkMode(hdc, TRANSPARENT);
            let child = HWND(lparam.0 as *mut _);
            let (title, subtitle, status, zone, message, footer) = with_app(|app| {
                (
                    app.title,
                    app.subtitle,
                    app.status,
                    app.zone,
                    app.message,
                    app.footer,
                )
            })
            .unwrap_or_default();
            let brush = if child == title || child == subtitle {
                let _ = SetTextColor(hdc, if child == title { TEXT() } else { MUTED() });
                HEADER_BRUSH.with(|cell| cell.get())
            } else if child == status || child == zone || child == message {
                if child == status {
                    let _ = SetTextColor(hdc, COLORREF(STATUS_COLOR.with(|cell| cell.get())));
                } else if child == zone {
                    let _ = SetTextColor(hdc, TEXT());
                } else {
                    let _ = SetTextColor(hdc, MUTED());
                }
                CARD_BRUSH.with(|cell| cell.get())
            } else {
                let _ = SetTextColor(hdc, MUTED());
                let _ = footer;
                BG_BRUSH.with(|cell| cell.get())
            };
            LRESULT(brush)
        }
        WM_DRAWITEM => {
            let dis = &*(lparam.0 as *const DRAWITEMSTRUCT);
            let font = with_app(|_| HFONT::default()).unwrap_or_default();
            let _ = font;
            if let Some(font) = FONT_BUTTON.with(|cell| {
                let value = cell.get();
                if value == 0 {
                    None
                } else {
                    Some(HFONT(value as *mut _))
                }
            }) {
                draw_button(dis, font);
            }
            LRESULT(1)
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as isize;
            match id {
                ID_NEW => select_new_zone(),
                ID_LAST => use_last_zone(),
                ID_PAUSE => toggle_pause(),
                _ => {}
            }
            let _ = SetFocus(Some(hwnd));
            LRESULT(0)
        }
        WM_KEYDOWN => {
            match wparam.0 as u16 {
                x if x == VK_N.0 => select_new_zone(),
                x if x == VK_U.0 => use_last_zone(),
                x if x == VK_P.0 => toggle_pause(),
                _ => {}
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            with_app(|app| {
                hide_preview();
                destroy_preview();
                app.detector.stop();
            });
            APP.with(|slot| *slot.borrow_mut() = None);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

thread_local! {
    static FONT_BUTTON: Cell<isize> = const { Cell::new(0) };
}

unsafe fn make_font(height: i32, weight: i32) -> HFONT {
    CreateFontW(
        height,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET,
        Default::default(),
        Default::default(),
        Default::default(),
        0,
        w!("Segoe UI"),
    )
}

fn main() {
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::SetProcessDPIAware();

        let instance = match GetModuleHandleW(None) {
            Ok(handle) => handle,
            Err(err) => {
                show_error(&format!("Unable to start BipWhenMove: {err}"));
                return;
            }
        };

        let bg_brush = solid_brush(BG());
        let header_brush = solid_brush(HEADER());
        let card_brush = solid_brush(CARD());
        BG_BRUSH.with(|cell| cell.set(bg_brush.0 as isize));
        HEADER_BRUSH.with(|cell| cell.set(header_brush.0 as isize));
        CARD_BRUSH.with(|cell| cell.set(card_brush.0 as isize));

        let app_icon = LoadIconW(Some(instance.into()), PCWSTR(1 as *const u16)).unwrap_or_default();
        let class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(main_proc),
            hInstance: instance.into(),
            hIcon: app_icon,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: bg_brush,
            lpszClassName: w!("BipWhenMoveMain"),
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            show_error("Unable to register the BipWhenMove window class.");
            return;
        }

        let hwnd = match CreateWindowExW(
            WS_EX_TOPMOST,
            w!("BipWhenMoveMain"),
            w!("BipWhenMove"),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            80,
            80,
            520,
            500,
            None,
            None,
            Some(instance.into()),
            None,
        ) {
            Ok(hwnd) => hwnd,
            Err(err) => {
                show_error(&format!("Unable to create the BipWhenMove window: {err}"));
                return;
            }
        };

        if !app_icon.is_invalid() {
            SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_BIG as usize)),
                Some(LPARAM(app_icon.0 as isize)),
            );
            SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_SMALL as usize)),
                Some(LPARAM(app_icon.0 as isize)),
            );
        }

        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const i32 as *const _,
            std::mem::size_of::<i32>() as u32,
        );

        let fonts = Fonts {
            title: make_font(-24, FW_BOLD.0 as i32),
            subtitle: make_font(-13, FW_NORMAL.0 as i32),
            body: make_font(-15, FW_NORMAL.0 as i32),
            button: make_font(-15, FW_SEMIBOLD.0 as i32),
        };
        FONT_BUTTON.with(|cell| cell.set(fonts.button.0 as isize));

        create_preview();
        build_ui(hwnd, &fonts);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
        );
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(Some(hwnd));

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = windows::Win32::UI::WindowsAndMessaging::TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = DeleteObject(fonts.title.into());
        let _ = DeleteObject(fonts.subtitle.into());
        let _ = DeleteObject(fonts.body.into());
        let _ = DeleteObject(fonts.button.into());
        let _ = DeleteObject(bg_brush.into());
        let _ = DeleteObject(header_brush.into());
        let _ = DeleteObject(card_brush.into());
        let _ = SelectObject;
        let _ = GetWindowLongPtrW;
        let _ = BM_SETSTYLE;
        let _ = HBRUSH::default();
    }
}
