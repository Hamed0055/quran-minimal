// Native Win32 front end. All reader state and drawing stay on the GUI thread.
// Release the thread-local borrow before calling APIs that can dispatch messages.
use crate::{canvas::Frame, ui::Reader};
use anyhow::{ensure, Result};
use std::{
    cell::RefCell,
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

struct App {
    reader: Reader,
    pixels: Vec<u8>,
    size: (i32, i32),
    wheel: i32,
}
thread_local! {static APP:RefCell<Option<App>>=const {RefCell::new(None)};}
const SAVE: usize = 1;
const CLOCK: usize = 2;

pub fn report(text: &str) {
    let msg: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe {
        MessageBoxW(
            null_mut(),
            msg.as_ptr(),
            w!("Quran Reader Minimal"),
            MB_ICONERROR,
        );
    }
}

unsafe fn copy(hwnd: HWND, text: String) {
    let utf: Vec<u16> = text.encode_utf16().chain([0]).collect();
    if OpenClipboard(hwnd) == 0 {
        return;
    }
    let mem = GlobalAlloc(GMEM_MOVEABLE, utf.len() * 2);
    if !mem.is_null() {
        let ptr = GlobalLock(mem).cast::<u16>();
        if !ptr.is_null() {
            ptr.copy_from_nonoverlapping(utf.as_ptr(), utf.len());
            GlobalUnlock(mem);
        }
        if ptr.is_null() || EmptyClipboard() == 0 || SetClipboardData(13, mem).is_null() {
            GlobalFree(mem);
        }
    }
    CloseClipboard();
}

fn with_app<T>(f: impl FnOnce(&mut App) -> T) -> T {
    APP.with_borrow_mut(|slot| f(slot.as_mut().expect("window lifetime")))
}
unsafe fn changed(hwnd: HWND) {
    let (text, quit) = with_app(|a| (a.reader.copy.take(), a.reader.quit));
    if let Some(text) = text {
        copy(hwnd, text);
    }
    if quit {
        PostMessageW(hwnd, WM_CLOSE, 0, 0);
    } else {
        SetTimer(hwnd, SAVE, 350, None);
        InvalidateRect(hwnd, null(), 0);
    }
}

unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    let mut rect = RECT::default();
    GetClientRect(hwnd, &mut rect);
    let (width, height) = (rect.right, rect.bottom);
    if width > 0 && height > 0 {
        with_app(|a| {
            let new = a.size != (width, height);
            if new {
                a.size = (width, height);
                a.pixels.resize(width as usize * height as usize * 4, 0);
            }
            // Negative DIB height makes the shared BGRA layout top-down.
            if a.reader
                .paint(Frame {
                    pixels: &mut a.pixels,
                    width,
                    height,
                    scale: 1,
                    bpp: 4,
                    slot: 0,
                    new,
                })
                .is_ok()
            {
                let info = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: width,
                        biHeight: -height,
                        biPlanes: 1,
                        biBitCount: 32,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                SetDIBitsToDevice(
                    dc,
                    0,
                    0,
                    width as u32,
                    height as u32,
                    0,
                    0,
                    0,
                    height as u32,
                    a.pixels.as_ptr().cast(),
                    &info,
                    DIB_RGB_COLORS,
                );
            }
        });
    }
    EndPaint(hwnd, &ps);
}

unsafe extern "system" fn window(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let point = POINT {
        x: lp as i16 as i32,
        y: (lp >> 16) as i16 as i32,
    };
    match msg {
        WM_GETMINMAXINFO => {
            let track = &mut *(lp as *mut MINMAXINFO);
            track.ptMinTrackSize = POINT { x: 400, y: 430 };
        }
        WM_PAINT => paint(hwnd),
        WM_ERASEBKGND => return 1,
        WM_SIZE => {
            InvalidateRect(hwnd, null(), 0);
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEMOVE => {
            let event = match msg {
                WM_LBUTTONDOWN => {
                    SetCapture(hwnd);
                    1
                }
                WM_LBUTTONUP => {
                    ReleaseCapture();
                    0
                }
                _ if GetCapture() == hwnd => 2,
                _ => return 0,
            };
            with_app(|a| a.reader.pointer(point.x, point.y, event));
            changed(hwnd);
        }
        WM_MOUSEWHEEL => {
            let mut p = point;
            ScreenToClient(hwnd, &mut p);
            with_app(|a| {
                a.wheel += (wp >> 16) as i16 as i32;
                while a.wheel.abs() >= 120 {
                    let d = a.wheel.signum();
                    a.wheel -= d * 120;
                    a.reader.pointer(p.x, p.y, -4 * d);
                }
            });
            changed(hwnd);
        }
        WM_KEYDOWN => {
            let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
            let code = match wp as u16 {
                VK_LEFT => 105,
                VK_RIGHT => 106,
                VK_UP => 103,
                VK_DOWN => 108,
                VK_HOME => 102,
                VK_PRIOR => 104,
                VK_NEXT => 109,
                VK_ESCAPE => 1,
                VK_RETURN => 28,
                VK_BACK => 14,
                VK_C if ctrl => 46,
                VK_F if ctrl => 33,
                _ => return DefWindowProcW(hwnd, msg, wp, lp),
            };
            with_app(|a| a.reader.key(code, None, ctrl));
            changed(hwnd);
        }
        WM_CHAR => {
            if let Some(c) = char::from_u32(wp as u32).filter(|c| !c.is_control()) {
                let scan = ((lp >> 16) & 255) as u32;
                with_app(|a| a.reader.key(scan, Some(c), false));
                changed(hwnd);
            }
        }
        WM_TIMER if wp == SAVE => {
            KillTimer(hwnd, SAVE);
            if let Err(e) = with_app(|a| a.reader.save()) {
                report(&e.to_string());
            }
        }
        WM_TIMER if wp == CLOCK => {
            with_app(|a| a.reader.state.refresh());
            InvalidateRect(hwnd, null(), 0);
        }
        WM_CLOSE | WM_QUERYENDSESSION => {
            if let Err(e) = with_app(|a| a.reader.save()) {
                report(&e.to_string());
                return 0;
            }
            if msg == WM_QUERYENDSESSION {
                return 1;
            }
            DestroyWindow(hwnd);
        }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

pub fn run(reader: Reader) -> Result<()> {
    APP.with_borrow_mut(|slot| {
        *slot = Some(App {
            reader,
            pixels: vec![],
            size: (0, 0),
            wheel: 0,
        })
    });
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(null());
        let name = w!("QuranMinimal");
        let class = WNDCLASSW {
            lpfnWndProc: Some(window),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hIcon: LoadIconW(instance, 1usize as _),
            lpszClassName: name,
            ..Default::default()
        };
        ensure!(
            RegisterClassW(&class) != 0,
            "RegisterClass: {}",
            std::io::Error::last_os_error()
        );
        let hwnd = CreateWindowExW(
            0,
            name,
            w!("Quran Reader Minimal"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1150,
            800,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        ensure!(
            !hwnd.is_null(),
            "CreateWindow: {}",
            std::io::Error::last_os_error()
        );
        ShowWindow(hwnd, SW_SHOWMAXIMIZED);
        SetTimer(hwnd, CLOCK, 60000, None);
        let mut msg = MSG::default();
        loop {
            let status = GetMessageW(&mut msg, null_mut(), 0, 0);
            ensure!(status >= 0, "GetMessage failed");
            if status == 0 {
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    APP.with_borrow_mut(|slot| *slot = None);
    Ok(())
}
