#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use chrono::Local;
use std::mem::size_of;
use std::ptr::null_mut;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AddFontResourceExW, BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC,
    CreateFontW, CreateSolidBrush, DEFAULT_CHARSET, DEFAULT_PITCH, DT_RIGHT, DT_SINGLELINE,
    DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, EndPaint, FF_DONTCARE, FR_PRIVATE, FW_NORMAL,
    FillRect, GetStockObject, HBRUSH, HDC, HGDIOBJ, InvalidateRect, OUT_DEFAULT_PRECIS,
    PAINTSTRUCT, RemoveFontResourceExW, SRCCOPY, SelectObject, SetBkColor, SetBkMode, SetTextColor,
    TRANSPARENT,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegDeleteValueW, RegSetValueExW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect,
    GetMessageW, GetWindowRect, HMENU, HWND_BOTTOM, IDC_ARROW, KillTimer, LWA_COLORKEY,
    LoadCursorW, MSG, PostQuitMessage, RegisterClassW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, SendMessageW, SetLayeredWindowAttributes, SetTimer, SetWindowPos,
    TranslateMessage, WINDOW_EX_STYLE, WM_CREATE, WM_DESTROY, WM_ERASEBKGND, WM_LBUTTONDOWN,
    WM_NCLBUTTONDOWN, WM_PAINT, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE,
};
use windows::core::PCWSTR;

const CLASS_NAME: &str = "RustyWidgetClockClass";
const WINDOW_TITLE: &str = "Rusty Widget Clock";
const STARTUP_VALUE_NAME: &str = "RustyWidgetClock";
const TIMER_ID: usize = 1;
const HIDE_BTN_TIMER_ID: usize = 2;
const HIDE_BTN_DELAY_MS: u32 = 3000;
const CLOSE_BTN_SIZE: i32 = 44;
const TIMER_INTERVAL_MS: u32 = 1000;
static mut SHOW_CLOSE_BTN: bool = false;
static mut CLOCK_FONT: windows::Win32::Graphics::Gdi::HFONT = windows::Win32::Graphics::Gdi::HFONT(std::ptr::null_mut());
static mut DATE_FONT: windows::Win32::Graphics::Gdi::HFONT = windows::Win32::Graphics::Gdi::HFONT(std::ptr::null_mut());
static mut CLOSE_FONT: windows::Win32::Graphics::Gdi::HFONT = windows::Win32::Graphics::Gdi::HFONT(std::ptr::null_mut());
static mut BG_BRUSH: HBRUSH = HBRUSH(std::ptr::null_mut());
static mut CLOSE_BG_BRUSH: HBRUSH = HBRUSH(std::ptr::null_mut());
const WINDOW_WIDTH: i32 = 1060;
const WINDOW_HEIGHT: i32 = 275;
const FONT_HEIGHT: i32 = 140;
const DATE_FONT_HEIGHT: i32 = 62;
const FONT_FACE_NAME: &str = "NegativeSpace";

fn font_file_path() -> Vec<u16> {
    let filename = "NegativeSpace.ttf";
    // Try next to the exe first (correct for deployed builds), then cwd (handy during development)
    let path = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(filename)))
        .filter(|p| p.exists())
        .unwrap_or_else(|| std::path::PathBuf::from(filename));
    to_wide(path.to_str().unwrap_or(filename))
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn position_file_path() -> std::path::PathBuf {
    let dir =
        std::path::PathBuf::from(std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string()))
            .join(STARTUP_VALUE_NAME);
    let _ = std::fs::create_dir_all(&dir);
    dir.join("position.txt")
}

fn load_position() -> Option<(i32, i32)> {
    let content = std::fs::read_to_string(position_file_path()).ok()?;
    let mut parts = content.trim().splitn(2, ',');
    let x: i32 = parts.next()?.parse().ok()?;
    let y: i32 = parts.next()?.parse().ok()?;
    Some((x, y))
}

fn install_startup() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("Could not resolve exe path: {e}"))?;
    let key_path = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let value_name = to_wide(STARTUP_VALUE_NAME);
    let value_data = to_wide(&format!(
        "\"{}\"",
        exe.to_str()
            .ok_or_else(|| "Executable path is not valid UTF-8".to_string())?
    ));
    let mut key = HKEY::default();
    unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(key_path.as_ptr()),
            0,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
        .ok()
        .map_err(|e| format!("Failed to open startup registry key: {e}"))?;

        RegSetValueExW(
            key,
            PCWSTR(value_name.as_ptr()),
            0,
            REG_SZ,
            Some(std::slice::from_raw_parts(
                value_data.as_ptr() as *const u8,
                value_data.len() * size_of::<u16>(),
            )),
        )
        .ok()
        .map_err(|e| format!("Failed to write startup registry value: {e}"))?;

        let _ = RegCloseKey(key);
    }
    Ok(())
}

fn uninstall_startup() -> Result<(), String> {
    let key_path = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let value_name = to_wide(STARTUP_VALUE_NAME);
    let mut key = HKEY::default();
    unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(key_path.as_ptr()),
            0,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
        .ok()
        .map_err(|e| format!("Failed to open startup registry key: {e}"))?;

        let _ = RegDeleteValueW(key, PCWSTR(value_name.as_ptr()));
        let _ = RegCloseKey(key);
    }
    Ok(())
}

#[allow(unsafe_op_in_unsafe_fn)]
unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let font_path = font_file_path();
            AddFontResourceExW(PCWSTR(font_path.as_ptr()), FR_PRIVATE, None);
            let face_name = to_wide(FONT_FACE_NAME);

            CLOCK_FONT = CreateFontW(
                FONT_HEIGHT,
                0,
                0,
                0,
                FW_NORMAL.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET.0 as u32,
                OUT_DEFAULT_PRECIS.0 as u32,
                windows::Win32::Graphics::Gdi::CLIP_DEFAULT_PRECIS.0 as u32,
                windows::Win32::Graphics::Gdi::ANTIALIASED_QUALITY.0 as u32,
                (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
                PCWSTR(face_name.as_ptr()),
            );
            DATE_FONT = CreateFontW(
                DATE_FONT_HEIGHT,
                0,
                0,
                0,
                FW_NORMAL.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET.0 as u32,
                OUT_DEFAULT_PRECIS.0 as u32,
                windows::Win32::Graphics::Gdi::CLIP_DEFAULT_PRECIS.0 as u32,
                windows::Win32::Graphics::Gdi::ANTIALIASED_QUALITY.0 as u32,
                (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
                PCWSTR(face_name.as_ptr()),
            );
            CLOSE_FONT = CreateFontW(
                CLOSE_BTN_SIZE - 8,
                0,
                0,
                0,
                FW_NORMAL.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET.0 as u32,
                OUT_DEFAULT_PRECIS.0 as u32,
                windows::Win32::Graphics::Gdi::CLIP_DEFAULT_PRECIS.0 as u32,
                windows::Win32::Graphics::Gdi::ANTIALIASED_QUALITY.0 as u32,
                (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
                PCWSTR(face_name.as_ptr()),
            );
            BG_BRUSH = CreateSolidBrush(COLORREF(0));
            CLOSE_BG_BRUSH = CreateSolidBrush(COLORREF(0x002222CC));

            let _ = SetTimer(hwnd, TIMER_ID, TIMER_INTERVAL_MS, None);
            let _ = SetWindowPos(
                hwnd,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let btn = RECT {
                left: rc.right - CLOSE_BTN_SIZE,
                top: 0,
                right: rc.right,
                bottom: CLOSE_BTN_SIZE,
            };
            if SHOW_CLOSE_BTN && x >= btn.left && x < btn.right && y >= btn.top && y < btn.bottom {
                let mut wr = RECT::default();
                let _ = GetWindowRect(hwnd, &mut wr);
                let _ = std::fs::write(position_file_path(), format!("{},{}", wr.left, wr.top));
                PostQuitMessage(0);
            } else if SHOW_CLOSE_BTN {
                SHOW_CLOSE_BTN = false;
                let _ = KillTimer(hwnd, HIDE_BTN_TIMER_ID);
                let _ = InvalidateRect(hwnd, None, true);
                let _ = ReleaseCapture();
                SendMessageW(hwnd, WM_NCLBUTTONDOWN, WPARAM(2), LPARAM(0));
            } else {
                SHOW_CLOSE_BTN = true;
                let _ = SetTimer(hwnd, HIDE_BTN_TIMER_ID, HIDE_BTN_DELAY_MS, None);
                let _ = InvalidateRect(hwnd, None, true);
            }
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_ID {
                let _ = InvalidateRect(hwnd, None, true);
            } else if wparam.0 == HIDE_BTN_TIMER_ID {
                SHOW_CLOSE_BTN = false;
                let _ = KillTimer(hwnd, HIDE_BTN_TIMER_ID);
                let _ = InvalidateRect(hwnd, None, true);
            }
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc: HDC = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;

            let mem_dc: HDC = CreateCompatibleDC(hdc);
            let mem_bmp = CreateCompatibleBitmap(hdc, w, h);
            let old_bmp = SelectObject(mem_dc, HGDIOBJ(mem_bmp.0));

            let _ = FillRect(mem_dc, &rc, BG_BRUSH);

            let old_font = SelectObject(mem_dc, HGDIOBJ(CLOCK_FONT.0));
            let _ = SetBkMode(mem_dc, TRANSPARENT);
            let _ = SetBkColor(mem_dc, COLORREF(0));
            let _ = SetTextColor(mem_dc, COLORREF(0x00F0F0F0));
            let mut text_buf = to_wide(&Local::now().format("%I:%M:%S %p").to_string());
            let _ = DrawTextW(
                mem_dc,
                text_buf.as_mut_slice(),
                &mut RECT {
                    left: rc.left,
                    top: rc.top,
                    right: rc.right,
                    bottom: rc.bottom - 150,
                },
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
            );

            let _ = SelectObject(mem_dc, HGDIOBJ(DATE_FONT.0));
            let mut date_buf = to_wide(&Local::now().format("%A, %B %-d").to_string());
            let _ = DrawTextW(
                mem_dc,
                date_buf.as_mut_slice(),
                &mut RECT {
                    left: rc.left,
                    top: rc.bottom - 150,
                    right: rc.right - 35,
                    bottom: rc.bottom,
                },
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
            );

            if SHOW_CLOSE_BTN {
                let _ = FillRect(
                    mem_dc,
                    &RECT {
                        left: rc.right - CLOSE_BTN_SIZE,
                        top: 0,
                        right: rc.right,
                        bottom: CLOSE_BTN_SIZE,
                    },
                    CLOSE_BG_BRUSH,
                );

                let _ = SelectObject(mem_dc, HGDIOBJ(CLOSE_FONT.0));
                let _ = SetBkMode(mem_dc, TRANSPARENT);
                let _ = SetTextColor(mem_dc, COLORREF(0x00FFFFFF));
                let mut x_buf = to_wide("×");
                let _ = DrawTextW(
                    mem_dc,
                    x_buf.as_mut_slice(),
                    &mut RECT {
                        left: rc.right - CLOSE_BTN_SIZE,
                        top: 0,
                        right: rc.right,
                        bottom: CLOSE_BTN_SIZE,
                    },
                    DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
                );
            }

            let _ = SelectObject(mem_dc, old_font);
            let _ = BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
            let _ = SelectObject(mem_dc, old_bmp);
            let _ = DeleteObject(HGDIOBJ(mem_bmp.0));
            let _ = DeleteDC(mem_dc);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = DeleteObject(HGDIOBJ(CLOCK_FONT.0));
            let _ = DeleteObject(HGDIOBJ(DATE_FONT.0));
            let _ = DeleteObject(HGDIOBJ(CLOSE_FONT.0));
            let _ = DeleteObject(HGDIOBJ(BG_BRUSH.0));
            let _ = DeleteObject(HGDIOBJ(CLOSE_BG_BRUSH.0));
            let font_path = font_file_path();
            let _ = RemoveFontResourceExW(PCWSTR(font_path.as_ptr()), FR_PRIVATE.0, None);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn run_clock_window() -> Result<(), String> {
    unsafe {
        let hinstance = HINSTANCE::default();
        let class_name = to_wide(CLASS_NAME);
        let window_title = to_wide(WINDOW_TITLE);

        let wnd_class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance,
            lpszClassName: PCWSTR(class_name.as_ptr()),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH(GetStockObject(windows::Win32::Graphics::Gdi::BLACK_BRUSH).0),
            ..Default::default()
        };

        if RegisterClassW(&wnd_class) == 0 {
            return Err("Failed to register window class".to_string());
        }

        let (init_x, init_y) = load_position().unwrap_or((60, 60));

        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(WS_EX_LAYERED.0 | WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(window_title.as_ptr()),
            WS_POPUP | WS_VISIBLE,
            init_x,
            init_y,
            WINDOW_WIDTH,
            WINDOW_HEIGHT,
            HWND::default(),
            HMENU::default(),
            hinstance,
            Some(null_mut()),
        )
        .map_err(|e| format!("Failed to create window: {e}"))?;

        SetLayeredWindowAttributes(hwnd, COLORREF(0), 0, LWA_COLORKEY)
            .map_err(|e| format!("Failed to set layered transparency: {e}"))?;

        let mut msg = MSG::default();
        loop {
            if GetMessageW(&mut msg, HWND::default(), 0, 0).0 <= 0 {
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.iter().any(|a| a == "--install-startup") {
        match install_startup() {
            Ok(()) => {
                println!("Startup enabled (Current User Run key).");
                return;
            }
            Err(e) => {
                eprintln!("Could not enable startup: {e}");
                std::process::exit(1);
            }
        }
    }

    if args.iter().any(|a| a == "--reset") {
        let dir =
            std::path::PathBuf::from(std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string()))
                .join(STARTUP_VALUE_NAME);
        match std::fs::remove_dir_all(&dir) {
            Ok(()) => {
                println!("Reset: removed {}", dir.display());
                return;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                println!("Nothing to reset (folder does not exist).");
                return;
            }
            Err(e) => {
                eprintln!("Could not reset: {e}");
                std::process::exit(1);
            }
        }
    }

    if args.iter().any(|a| a == "--uninstall-startup") {
        match uninstall_startup() {
            Ok(()) => {
                println!("Startup disabled.");
                return;
            }
            Err(e) => {
                eprintln!("Could not disable startup: {e}");
                std::process::exit(1);
            }
        }
    }

    if let Err(e) = run_clock_window() {
        eprintln!("Clock failed: {e}");
        std::process::exit(1);
    }
}
