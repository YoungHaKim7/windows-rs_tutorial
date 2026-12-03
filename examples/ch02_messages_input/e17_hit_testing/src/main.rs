//! e17 — Hit Testing: a frameless window you can still drag
//!
//! What you learn:
//! * `WM_NCHITTEST` — before every mouse action Windows asks the window
//!   "what part of you is under this point?" The answer (an HT* code)
//!   decides what the click *means*: client area, title bar, border...
//! * Returning `HTCAPTION` for your own painted strip makes Windows drag
//!   the window for you — the whole move loop, for free
//! * `WS_POPUP`: a window with no frame at all — you draw everything
//! * `WM_NCHITTEST` coordinates are in **screen** space, unlike the client
//!   coordinates of ordinary mouse messages: `ScreenToClient` converts
//!
//! Drag the colored strip to move the window. Click the X box (or press
//! Esc) to close — there is no real title bar to do it for you.
//!
//! New Win32 APIs: `WM_NCHITTEST`, `ScreenToClient`, `HTCAPTION`/`HTCLIENT`.
//!
//! Run: `cargo run -p e17_hit_testing`

use windows::{
    Win32::Foundation::*, Win32::Graphics::Gdi::*, Win32::System::LibraryLoader::*,
    Win32::UI::Input::KeyboardAndMouse::*, Win32::UI::WindowsAndMessaging::*, core::*,
};

const CAPTION_HEIGHT: i32 = 40; // our hand-painted title strip
const CLOSE_WIDTH: i32 = 48; // the X box at its right end

fn main() {
    unsafe {
        let instance = GetModuleHandleW(PCWSTR::null()).expect("GetModuleHandleW failed");

        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).expect("LoadCursorW failed"),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as _),
            lpszClassName: w!("e17_class"),
            style: CS_HREDRAW | CS_VREDRAW,
            ..Default::default()
        };
        debug_assert!(RegisterClassW(&wc) != 0);

        // WS_POPUP = no caption, no border, no system menu. (It happens to
        // be a u32 constant in this crate, unlike most WS_* values.)
        let _hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("e17_class"),
            w!("e17 · Hit Testing"),
            WS_POPUP | WS_VISIBLE,
            240,
            200,
            560,
            300,
            None,
            None,
            Some(instance.into()),
            None,
        )
        .expect("CreateWindowExW failed");

        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

fn mouse_pos(lparam: LPARAM) -> (i32, i32) {
    let x = (lparam.0 & 0xffff) as i16 as i32;
    let y = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
    (x, y)
}

/// Is this client-area point inside our painted close box?
unsafe fn in_close_box(hwnd: HWND, x: i32, y: i32) -> bool {
    unsafe {
        let mut rect = RECT::default();
        _ = GetClientRect(hwnd, &mut rect);
        y < CAPTION_HEIGHT && x >= rect.right - CLOSE_WIDTH
    }
}

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match message {
            WM_NCHITTEST => {
                // lparam holds SCREEN coordinates here. Convert to client
                // space so we can compare against our own layout.
                let (sx, sy) = mouse_pos(lparam);
                let mut point = POINT { x: sx, y: sy };
                _ = ScreenToClient(hwnd, &mut point);

                if in_close_box(hwnd, point.x, point.y) {
                    // Report "client area" so the click reaches us as a
                    // normal WM_LBUTTONUP below.
                    LRESULT(HTCLIENT as isize)
                } else if point.y < CAPTION_HEIGHT {
                    // The lie that makes it all work: claim this strip is a
                    // title bar. Windows then runs its standard drag loop.
                    LRESULT(HTCAPTION as isize)
                } else {
                    LRESULT(HTCLIENT as isize)
                }
            }
            WM_LBUTTONUP => {
                let (x, y) = mouse_pos(lparam);
                if in_close_box(hwnd, x, y) {
                    _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            WM_KEYDOWN => {
                if wparam.0 as i32 == VK_ESCAPE.0 as i32 {
                    _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);

                let mut rect = RECT::default();
                _ = GetClientRect(hwnd, &mut rect);

                // The fake title strip.
                let strip = RECT {
                    bottom: CAPTION_HEIGHT,
                    ..rect
                };
                FillRect(hdc, &strip, GetSysColorBrush(COLOR_HIGHLIGHT));

                _ = SetBkMode(hdc, TRANSPARENT);
                _ = SetTextColor(hdc, COLORREF(0x00FF_FFFF)); // white (0x00BBGGRR)
                _ = TextOutW(hdc, 14, 11, w!("Drag me — I answer HTCAPTION").as_wide());

                // The close box: a darker patch with an X.
                let close = RECT {
                    left: rect.right - CLOSE_WIDTH,
                    top: 0,
                    right: rect.right,
                    bottom: CAPTION_HEIGHT,
                };
                FillRect(hdc, &close, GetSysColorBrush(COLOR_WINDOWTEXT));
                _ = TextOutW(hdc, close.left + 19, 11, w!("X").as_wide());

                // Body text, plus a 1px frame since WS_POPUP has no border.
                _ = SetTextColor(hdc, COLORREF(0x0000_0000));
                _ = TextOutW(
                    hdc,
                    14,
                    CAPTION_HEIGHT + 20,
                    w!("The area below the strip answers HTCLIENT: no dragging here.").as_wide(),
                );
                _ = TextOutW(
                    hdc,
                    14,
                    CAPTION_HEIGHT + 48,
                    w!("Esc or the X box closes the window.").as_wide(),
                );
                FrameRect(hdc, &rect, GetSysColorBrush(COLOR_WINDOWTEXT));

                _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}
