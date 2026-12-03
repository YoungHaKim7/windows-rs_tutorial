//! e04 — Hello, Paint!: drawing text in the client area
//!
//! What you learn:
//! * `WM_PAINT`: the message Windows sends whenever the client area needs
//!   redrawing (first show, resize, un-cover, minimize/restore, ...)
//! * The `BeginPaint` / `EndPaint` pair and the device context (HDC)
//! * `DrawTextW` with the `DT_CENTER | DT_VCENTER | DT_SINGLELINE` flags
//! * Why you must never cache an HDC — get it fresh in every WM_PAINT
//!
//! New Win32 APIs:
//! * `BeginPaint` / `EndPaint` — validate the dirty region, borrow an HDC
//! * `GetClientRect` — the drawable rectangle, in *client coordinates*
//! * `DrawTextW` — formatted text drawing (alignment, wrapping, ellipsis...)
//!
//! Run: `cargo run -p e04_hello_paint`

use windows::{
    Win32::Foundation::*, Win32::Graphics::Gdi::*, Win32::System::LibraryLoader::*,
    Win32::UI::WindowsAndMessaging::*, core::*,
};

fn main() {
    unsafe {
        let instance = GetModuleHandleW(PCWSTR::null()).expect("GetModuleHandleW failed");

        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).expect("LoadCursorW failed"),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as _),
            lpszClassName: w!("e04_class"),
            style: CS_HREDRAW | CS_VREDRAW,
            ..Default::default()
        };
        debug_assert!(RegisterClassW(&wc) != 0);

        let _hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("e04_class"),
            w!("e04 · Hello, Paint!"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            640,
            240,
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
                // PAINTSTRUCT carries the clip region and other details;
                // BeginPaint fills it in and hands us a device context.
                // The HDC is a *borrowed* handle valid only until EndPaint.
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);

                // The client area = the drawable part, excluding title bar
                // and borders. Coordinates start at (0,0) in its top-left.
                let mut rect = RECT::default();
                _ = GetClientRect(hwnd, &mut rect);

                // DrawTextW is the "formatted" text API: give it the text,
                // a rectangle, and flags; it does the layout.
                //   text is a &mut [u16]; the slice length is the char count
                //   DT_SINGLELINE = no wrapping
                //   rect is &mut because DT_* can modify it (e.g. DT_CALCRECT)
                let mut text: Vec<u16> = "Hello, World!".encode_utf16().collect();
                DrawTextW(
                    hdc,
                    &mut text,
                    &mut rect,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );

                // EndPaint releases the DC and — crucially — *validates*
                // the painted region. Without it Windows would keep sending
                // WM_PAINT forever (try commenting it out!).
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
