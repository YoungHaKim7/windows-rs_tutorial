//! e62 — Font Picker: ChooseFontW, LOGFONTW, CreateFontIndirectW
//!
//! What you learn:
//! * `ChooseFontW` — the Fonts dialog. It works on a `LOGFONTW` (a font
//!   *description*: height, weight, italic, face name — 14 fields, no
//!   handle yet) that the dialog edits IN PLACE
//! * The flag trio: `CF_INITTOLOGFONTSTRUCT` (open the dialog showing the
//!   font our LOGFONTW describes), `CF_SCREENFONTS` (offer screen fonts,
//!   not printer fonts), `CF_EFFECTS` (show the strikeout/underline/color
//!   controls — color comes back in `CHOOSEFONTW.rgbColors`)
//! * `CreateFontIndirectW` — LOGFONTW (description) → HFONT (handle). The
//!   same struct is the file format of RTF "font info", the registry's
//!   saved fonts, and this dialog — one struct to learn, everywhere used
//! * **Font lifetime**: an HFONT is a GDI object — delete it when done,
//!   but ONLY after nothing selects it anymore. The swap discipline here:
//!   create new → store → delete old (never while a DC holds it)
//!
//! New Win32 APIs: `ChooseFontW`, `CHOOSEFONTW`, `LOGFONTW`,
//! `CreateFontIndirectW`, `SelectObject` with HFONT.
//!
//! Run: `cargo run -p e62_font_picker`

use windows::{
    Win32::Foundation::*,
    Win32::Graphics::Gdi::*,
    Win32::System::LibraryLoader::*,
    Win32::UI::Controls::Dialogs::*,
    Win32::UI::WindowsAndMessaging::*,
    core::*,
};

/// Main-window button that opens the font dialog.
const IDC_FONT: i32 = 1001;

#[derive(Default)]
struct State {
    logfont: LOGFONTW, // the current font DESCRIPTION (dialog edits this)
    font: HFONT,       // the compiled handle (null until first created)
    color: COLORREF,   // CF_EFFECTS color; 0 = black
}

fn main() {
    unsafe {
        let instance = GetModuleHandleW(PCWSTR::null()).expect("GetModuleHandleW failed");

        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).expect("LoadCursorW failed"),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as _),
            lpszClassName: w!("e62_class"),
            style: CS_HREDRAW | CS_VREDRAW,
            ..Default::default()
        };
        debug_assert!(RegisterClassW(&wc) != 0);

        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("e62_class"),
            w!("e62 · Font Picker — the sample wears the choice"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            560,
            300,
            None,
            None,
            Some(instance.into()),
            None,
        ).expect("CreateWindowExW failed");

        let state = Box::into_raw(Box::<State>::default());
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize);

        // Seed a starting description: lfHeight NEGATIVE means "em height
        // in pixels" (positive means cell height including internal
        // leading — almost never what you want). FW_NORMAL = 400,
        // FW_BOLD = 700; the rest zero is fine. Copy the face name into
        // the fixed [WCHAR; 32] array, null included.
        if let Some(s) = state_of(hwnd) {
            s.logfont.lfHeight = -28;
            s.logfont.lfWeight = FW_NORMAL;
            for (i, u) in "Segoe UI".encode_utf16().enumerate() {
                s.logfont.lfFaceName[i] = u;
            }
            s.font = CreateFontIndirectW(&s.logfont);
            debug_assert!(!s.font.is_invalid());
        }

        let font_button = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("BUTTON"),
            w!("Font..."),
            WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | BS_PUSHBUTTON as u32),
            20,
            20,
            100,
            32,
            Some(hwnd),
            Some(HMENU(IDC_FONT as _)),
            Some(instance.into()),
            None,
        ).expect("CreateWindowExW failed");

        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

unsafe fn state_of(hwnd: HWND) -> Option<&'static mut State> {
    unsafe {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State;
        (!ptr.is_null()).then(|| &mut *ptr)
    }
}

fn to_wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe extern "system" fn wndproc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        let Some(state) = state_of(hwnd) else {
            return DefWindowProcW(hwnd, message, wparam, lparam);
        };

        match message {
            WM_COMMAND => {
                let notification = ((wparam.0 >> 16) & 0xffff) as u32;
                let control_id = (wparam.0 & 0xffff) as u32;
                if notification == BN_CLICKED && control_id == IDC_FONT as u32 {
                    let mut cf = CHOOSEFONTW {
                        lStructSize: std::mem::size_of::<CHOOSEFONTW>() as u32,
                        hwndOwner: hwnd,
                        // The dialog reads this to preset its controls
                        // (CF_INITTOLOGFONTSTRUCT) and writes the user's
                        // choices back into the same struct on OK.
                        lpLogFont: &mut state.logfont,
                        Flags: CF_INITTOLOGFONTSTRUCT | CF_SCREENFONTS | CF_EFFECTS,
                        rgbColors: state.color, // in/out with CF_EFFECTS
                        ..Default::default()
                    };
                    if ChooseFontW(&mut cf).0 != 0 {
                        state.color = cf.rgbColors;

                        // LOGFONTW → HFONT, then the careful swap:
                        let new_font = CreateFontIndirectW(&state.logfont);
                        let old_font = state.font;
                        state.font = new_font;
                        // Delete the OLD one only now — after the swap, and
                        // only because no DC selects it at this moment
                        // (WM_PAINT always restores before returning).
                        // Deleting a font a DC still holds = undefined.
                        if !old_font.is_invalid() {
                            _ = DeleteObject(old_font.into());
                        }
                        _ = InvalidateRect(Some(hwnd), None, true);
                    }
                }
                LRESULT(0)
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                let mut rect = RECT::default();
                _ = GetClientRect(hwnd, &mut rect);

                let old_font = SelectObject(hdc, state.font.into());
                let old_color = SetTextColor(hdc, state.color);
                _ = SetBkMode(hdc, TRANSPARENT);

                let mut sample = to_wide("Sphinx of black quartz, judge my vow! 0123");
                let mut r = rect;
                r.left += 20;
                r.top += 90;
                r.right -= 20;
                let sample_len = sample.len() - 1; // drop the NUL from the length
                _ = DrawTextW(
                    hdc,&mut sample[..sample_len],
                    &mut r,
                    DT_SINGLELINE | DT_VCENTER,
                );

                // Describe what's on screen straight from the LOGFONTW.
                let face_end = state
                    .logfont
                    .lfFaceName
                    .iter()
                    .position(|&u| u == 0)
                    .unwrap_or(0);
                let face = String::from_utf16_lossy(&state.logfont.lfFaceName[..face_end]);
                let info = to_wide(&format!(
                    "{} {} — height {} px, weight {}",
                    face,
                    if state.logfont.lfWeight == FW_BOLD {
                        "bold"
                    } else {
                        "regular"
                    },
                    -state.logfont.lfHeight,
                    state.logfont.lfWeight
                ));
                let info_color = SetTextColor(hdc, COLORREF(0x404040));
                _ = TextOutW(
                    hdc,
                    20,
                    60,&info[..info.len() - 1],
                );
                SetTextColor(hdc, info_color);

                SetTextColor(hdc, old_color);
                SelectObject(hdc, old_font);
                _ = SetBkMode(hdc, OPAQUE);
                _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_DESTROY => {
                // The LAST font dies here — still exactly one delete per
                // create, just at the other end of the lifetime.
                if !state.font.is_invalid() {
                    _ = DeleteObject(state.font.into());
                }
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State;
                if !ptr.is_null() {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Box::from_raw(ptr));
                }
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}
