//! e07 — Fonts & Text: typefaces, colors, and angles
//!
//! What you learn:
//! * `CreateFontW` — requesting a font (family, size, weight, italic...)
//!   and what "height 0 / width 0" mean (let GDI pick aspect ratio)
//! * `SelectObject` — the GDI idiom: tools (pen/brush/font) are selected
//!   into a device context; *restore the old one* when done
//! * `SetTextColor` / `SetBkMode(TRANSPARENT)` — colored text that doesn't
//!   stamp an opaque box behind the glyphs
//! * Text rotation via `lfEscapement` (tenths of a degree)
//! * GDI objects leak! Every CreateFontW needs a DeleteObject.
//!
//! New Win32 APIs:
//! * `CreateFontW`, `SelectObject`, `DeleteObject` (wingdi)
//! * `SetTextColor`, `SetBkMode`, `TextOutW` (wingdi)
//!
//! Run: `cargo run -p e07_fonts_and_text`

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
            lpszClassName: w!("e07_class"),
            style: CS_HREDRAW | CS_VREDRAW,
            ..Default::default()
        };
        debug_assert!(RegisterClassW(&wc) != 0);

        let _hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("e07_class"),
            w!("e07 · Fonts & Text"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            640,
            400,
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

/// COLORREF layout is 0x00_BB_GG_RR (blue high, red low) — the reverse of
/// the more intuitive RGB. windows-rs has no RGB() macro, so:
fn rgb(red: u8, green: u8, blue: u8) -> COLORREF {
    COLORREF((red as u32) | ((green as u32) << 8) | ((blue as u32) << 16))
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

                // ---- A big title in Segoe UI Semibold ----------------------
                let title_font = CreateFontW(
                    48,                   // height in logical px (0 = "size from width")
                    0,                    // width: 0 = keep the font's natural aspect ratio
                    0,                    // escapement: rotation of the text line (tenths of deg)
                    0,                    // orientation: rotation of individual glyphs
                    FW_SEMIBOLD.0 as i32, // weight: 400 normal, 700 bold, 100..900
                    0,                    // italic
                    0,                    // underline
                    0,                    // strikeout
                    DEFAULT_CHARSET,
                    OUT_DEFAULT_PRECIS,
                    CLIP_DEFAULT_PRECIS,
                    CLEARTYPE_QUALITY,
                    (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
                    w!("Segoe UI"), // the requested family (best effort)
                );

                // SelectObject swaps a tool into the DC and returns the old
                // one — keep it! Restoring it later is the GDI etiquette.
                let old_font = SelectObject(hdc, title_font.into());

                // TRANSPARENT background mode = don't paint the box behind
                // glyphs (OPAQUE would stamp the current background color).
                _ = SetBkMode(hdc, TRANSPARENT);

                _ = SetTextColor(hdc, rgb(0x1E, 0x3A, 0x8D));
                _ = TextOutW(hdc, 40, 30, w!("Segoe UI · 48px semibold").as_wide());

                // ---- Italic red subtitle, same technique, new font --------
                let sub_font = CreateFontW(
                    26,
                    0,
                    0,
                    0,
                    FW_NORMAL.0 as i32,
                    1, // italic = TRUE
                    0,
                    0,
                    DEFAULT_CHARSET,
                    OUT_DEFAULT_PRECIS,
                    CLIP_DEFAULT_PRECIS,
                    CLEARTYPE_QUALITY,
                    (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
                    w!("Georgia"),
                );
                SelectObject(hdc, sub_font.into());
                _ = SetTextColor(hdc, rgb(0xB0, 0x30, 0x30));
                _ = TextOutW(hdc, 40, 90, w!("Georgia · italic 26px").as_wide());

                // ---- Rotated text: escapement 450 = 45 degrees -------------
                let rotated = CreateFontW(
                    24,
                    0,
                    450, // rotate the whole line by 45° (tenths of a degree)
                    450, // rotate glyphs to match
                    FW_NORMAL.0 as i32,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET,
                    OUT_DEFAULT_PRECIS,
                    CLIP_DEFAULT_PRECIS,
                    CLEARTYPE_QUALITY,
                    (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
                    w!("Segoe UI"),
                );
                SelectObject(hdc, rotated.into());
                _ = SetTextColor(hdc, rgb(0x20, 0x80, 0x20));
                _ = TextOutW(
                    hdc,
                    60,
                    260,
                    w!("Rotated 45 degrees — lfEscapement").as_wide(),
                );

                // ---- Teardown: restore, then delete what we created -------
                SelectObject(hdc, old_font); // restore first...
                _ = DeleteObject(title_font.into()); // ...then free our objects
                _ = DeleteObject(sub_font.into());
                _ = DeleteObject(rotated.into());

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
