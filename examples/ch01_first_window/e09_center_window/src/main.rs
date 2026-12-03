//! e09 — Center Window: screen metrics and window placement
//!
//! What you learn:
//! * `GetSystemMetrics` — the query API for screen width/height, border
//!   sizes, scrollbar widths, "is it a touchscreen?" ... one function,
//!   ~100 SM_* indices
//! * Centering a window: compute (screen - window) / 2 before creating it
//! * `GetWindowRect` vs `GetClientRect`: full window in *screen*
//!   coordinates vs drawable area in *client* coordinates
//! * `WM_MOVE` + `InvalidateRect`: repaint when the window moves
//!
//! Drag the window around — the caption tracks its live position.
//!
//! New Win32 APIs:
//! * `GetSystemMetrics` (SM_CXSCREEN / SM_CYSCREEN)
//! * `GetWindowRect`, `WM_MOVE`, `InvalidateRect`
//!
//! Run: `cargo run -p e09_center_window`

use windows::{
    Win32::Foundation::*, Win32::Graphics::Gdi::*, Win32::System::LibraryLoader::*,
    Win32::UI::WindowsAndMessaging::*, core::*,
};

const WIDTH: i32 = 480;
const HEIGHT: i32 = 300;

fn main() {
    unsafe {
        let instance = GetModuleHandleW(PCWSTR::null()).expect("GetModuleHandleW failed");

        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).expect("LoadCursorW failed"),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as _),
            lpszClassName: w!("e09_class"),
            style: CS_HREDRAW | CS_VREDRAW,
            ..Default::default()
        };
        debug_assert!(RegisterClassW(&wc) != 0);

        // Ask the system how big the (primary) screen is. For multi-monitor
        // arrangements people usually prefer MonitorFromWindow +
        // GetMonitorInfoW — try that as homework once you reach e91.
        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);

        // Halves rounding down is fine: an odd difference would leave a
        // 0.5px imbalance — invisible.
        let x = (screen_w - WIDTH) / 2;
        let y = (screen_h - HEIGHT) / 2;

        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("e09_class"),
            w!("e09 · Center Window"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            x,
            y,
            WIDTH,
            HEIGHT,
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

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match message {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);

                // Where is the whole window on screen right now? (Compare:
                // GetClientRect always returns (0,0)-(w,h) — position-free.)
                let mut wr = RECT::default();
                _ = GetWindowRect(hwnd, &mut wr);

                let screen_w = GetSystemMetrics(SM_CXSCREEN);
                let screen_h = GetSystemMetrics(SM_CYSCREEN);
                let mut text = HSTRING::from(format!(
                    "Screen: {screen_w} x {screen_h}\n\
                     Window: ({}, {}) size {} x {}\n\n\
                     Drag me — WM_MOVE keeps this readout fresh.",
                    wr.left,
                    wr.top,
                    wr.right - wr.left,
                    wr.bottom - wr.top
                ));

                let mut rect = RECT::default();
                _ = GetClientRect(hwnd, &mut rect);
                rect.left += 24;
                rect.top += 24;
                rect.right -= 24;
                rect.bottom -= 24;

                // DT_WORDBREAK: wrap at the rect edges.
                let text_len = text.len() - 1; // drop the NUL from the length
                DrawTextW(
                    hdc,
                    &mut text[..text_len],
                    &mut rect,
                    DT_WORDBREAK | DT_NOCLIP,
                );

                _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }

            // Fired every time the window moves. Ask for a full repaint so
            // the position readout stays current (NULL rect = whole window).
            WM_MOVE => {
                _ = InvalidateRect(Some(hwnd), None, true);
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
