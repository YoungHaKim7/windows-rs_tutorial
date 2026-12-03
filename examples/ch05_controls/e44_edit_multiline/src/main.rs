//! e44 — Multiline Edit: free scrolling, and how word-wrap changes the feel
//!
//! What you learn:
//! * `ES_MULTILINE` turns an EDIT into a (very) mini text editor — you
//!   rarely build it yourself because the control brings its own caret,
//!   selection, clipboard and **scrollbars** (`WS_VSCROLL` + `ES_AUTOVSCROLL`)
//! * `ES_WANTRETURN`: without it, pressing Enter *clicks the default
//!   button* (dialog behavior) instead of inserting a newline
//! * Why `ES_AUTOHSCROLL` (off here) is the word-wrap switch: with it,
//!   lines grow sideways forever and the control grows a horizontal
//!   scrollbar; without it, text wraps at the right edge like Notepad
//!
//! New Win32 APIs: `ES_MULTILINE`, `ES_AUTOVSCROLL`, `ES_WANTRETURN`,
//! `WS_VSCROLL`, `EM_SETRECT` (mentioned).
//!
//! Run: `cargo run -p e44_edit_multiline`
//!
//! Try it: type more lines than fit, scroll with the wheel or the scrollbar,
//! select with the mouse, paste with Ctrl+V — all of it is free.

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
            lpszClassName: w!("e44_class"),
            style: CS_HREDRAW | CS_VREDRAW,
            ..Default::default()
        };
        debug_assert!(RegisterClassW(&wc) != 0);

        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("e44_class"),
            w!("e44 · Multiline Edit — scrolling is free"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            560,
            420,
            None,
            None,
            Some(instance.into()),
            None,
        )
        .expect("CreateWindowExW failed");

        // ---- The multiline EDIT -------------------------------------------------
        // Style-by-style, because each one changes the feel:
        //   ES_MULTILINE     — the multi-line engine (mandatory for the rest)
        //   ES_AUTOVSCROLL   — caret scrolls into view as you type past the end
        //   WS_VSCROLL       — a *window* scrollbar on the right edge. The
        //                      control implements all scrolling itself; we
        //                      never see a WM_VSCROLL for it (contrast e49!).
        //   ES_WANTRETURN    — Enter inserts \r\n instead of "click default
        //                      button" (dialog convention leaking through)
        //   WS_EX_CLIENTEDGE — the sunken border users expect from a text area
        // NOTE: ES_AUTOHSCROLL is deliberately NOT set. That single flag is
        // the word-wrap switch:
        //   * WITH ES_AUTOHSCROLL: long lines extend horizontally, the control
        //     grows an H scrollbar, Enter alone breaks lines (Notepad's
        //     "word wrap off" mode). Add WS_HSCROLL to see it.
        //   * WITHOUT it (here): text wraps at the right edge — softer,
        //     reading-friendly, "word wrap on".
        let hwnd_edit = CreateWindowExW(
            WS_EX_CLIENTEDGE,
            w!("EDIT"),
            w!(""),
            WINDOW_STYLE(
                WS_CHILD.0
                    | WS_VISIBLE.0
                    | ES_MULTILINE as u32
                    | ES_AUTOVSCROLL as u32
                    | ES_WANTRETURN as u32
                    | WS_VSCROLL.0,
            ),
            20,
            20,
            500,
            340,
            Some(hwnd),
            None,
            Some(instance.into()),
            None,
        )
        .expect("CreateWindowExW failed");

        // Load a long paragraph as the initial content. SetWindowTextW
        // replaces the whole text; the control reflows and re-scrolls for us.
        // In a real editor EM_SETRECT is the related call that shrinks the
        // *formatting rectangle* (the area text occupies inside the control)
        // — handy to reserve a margin, but the default is usually fine.
        let paragraph = "The multiline EDIT control is a small text editor \
that Windows ships in the box. It brings its own caret and selection, \
supports the clipboard, undo, and — most importantly for this example — \
scrolling: give it WS_VSCROLL and ES_AUTOVSCROLL and every line you type \
past the bottom simply scrolls into view. No message handling on our side.\n\n\
Scroll me with the wheel. Select me with the mouse. Type here — I am a \
real, focusable, editable control, not a painted rectangle.\n\n\
And because ES_AUTOHSCROLL is off, this long paragraph wraps at the right \
edge instead of running off sideways. One style bit, completely different \
feel — try adding ES_AUTOHSCROLL | WS_HSCROLL to the CreateWindowExW call \
and compare.";
        let wide: Vec<u16> = paragraph.encode_utf16().chain(std::iter::once(0)).collect();
        _ = SetWindowTextW(hwnd_edit, PCWSTR::from_raw(wide.as_ptr()));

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
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}
