//! e48 — Listbox: a visible list, single click vs double click
//!
//! What you learn:
//! * The LISTBOX control — the combobox's always-expanded sibling. Items go
//!   in with `LB_ADDSTRING`, the selection comes out with `LB_GETCURSEL` +
//!   `LB_GETTEXTLEN` + `LB_GETTEXT` (the same three-message dance as e47)
//! * **`LBS_NOTIFY` is not optional**: without it the listbox changes its
//!   selection in silence and the parent never receives `LBN_SELCHANGE` or
//!   `LBN_DBLCLK`. This is the classic "my click handler doesn't fire" bug.
//! * Two notifications, two intents: `LBN_SELCHANGE` (selection moved —
//!   update a status line) vs `LBN_DBLCLK` (user asked for action — open
//!   it, launch it, edit it). Single-click selects, double-click acts.
//! * `LB_SETCURSEL` — selecting programmatically (which, note, does NOT
//!   send LBN_SELCHANGE; the control can't tell you apart from itself)
//!
//! New Win32 APIs: `LB_ADDSTRING`, `LB_SETCURSEL`, `LB_GETCURSEL`,
//! `LB_GETTEXTLEN`, `LB_GETTEXT`, `LBN_SELCHANGE`, `LBN_DBLCLK`.
//!
//! Run: `cargo run -p e48_listbox`

use windows::{
    Win32::Foundation::*, Win32::Graphics::Gdi::*, Win32::System::LibraryLoader::*,
    Win32::UI::WindowsAndMessaging::*, core::*,
};

/// Control id of the listbox (WM_COMMAND's LOWORD).
const IDC_LIST: i32 = 1001;

/// The entries on offer — a quick tour of common Win32 control classes.
const ITEMS: [&str; 11] = [
    "BUTTON     push buttons, checkboxes, radio buttons, group boxes",
    "STATIC     labels, icons, simple frames",
    "EDIT       single- and multi-line text entry",
    "LISTBOX    this very control",
    "COMBOBOX   edit box + listbox folded into one",
    "SCROLLBAR  standalone scrollbars (e49)",
    "msctls_progress32   progress bars (e50)",
    "msctls_trackbar32   sliders (e51)",
    "msctls_updown32     spin buttons (e52)",
    "msctls_statusbar32  status bars (e53)",
    "ToolbarWindow32     toolbars (e54)",
];

#[derive(Default)]
struct State {
    selected: String, // text of the current selection ("" = none)
}

fn main() {
    unsafe {
        let instance = GetModuleHandleW(PCWSTR::null()).expect("GetModuleHandleW failed");

        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).expect("LoadCursorW failed"),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as _),
            lpszClassName: w!("e48_class"),
            style: CS_HREDRAW | CS_VREDRAW,
            ..Default::default()
        };
        debug_assert!(RegisterClassW(&wc) != 0);

        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("e48_class"),
            w!("e48 · Listbox — click, then double-click"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            560,
            380,
            None,
            None,
            Some(instance.into()),
            None,
        )
        .expect("CreateWindowExW failed");

        let state = Box::into_raw(Box::<State>::default());
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize);

        // ---- The listbox child ------------------------------------------------
        // LBS_NOTIFY is THE style everyone forgets: it is what makes the
        // listbox report clicks to its parent as WM_COMMAND notifications.
        // Omit it and this example goes silent — the selection still moves,
        // visually, but LBN_SELCHANGE / LBN_DBLCLK never arrive. (The
        // combobox needed no such opt-in; listboxes predate that politeness.)
        // WS_VSCROLL gives the box its own scrollbar once the entries
        // outgrow its height.
        let list = CreateWindowExW(
            WS_EX_CLIENTEDGE,
            w!("LISTBOX"),
            w!(""),
            WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | LBS_NOTIFY as u32 | WS_VSCROLL.0),
            20,
            20,
            510,
            240,
            Some(hwnd),
            Some(HMENU(IDC_LIST as _)),
            Some(instance.into()),
            None,
        )
        .expect("CreateWindowExW failed");

        for item in ITEMS {
            let wide = to_wide(item);
            SendMessageW(
                list,
                LB_ADDSTRING,
                None,
                Some(LPARAM(wide.as_ptr() as isize)),
            );
        }
        // Preselect entry 0. Note for later: this does NOT trigger
        // LBN_SELCHANGE — programmatic changes never notify, so update any
        // dependent state yourself right next to the call.
        SendMessageW(list, LB_SETCURSEL, None, None);
        if let Some(s) = state_of(hwnd) {
            s.selected = ITEMS[0].to_string();
        }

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

/// Read the text of the listbox's current selection, or None when nothing
/// is selected. Same shape as reading a combobox entry or window text:
/// index, then length, then buffer.
unsafe fn selected_text(list: HWND) -> Option<String> {
    unsafe {
        let index = SendMessageW(list, LB_GETCURSEL, None, None).0 as i32;
        if index < 0 {
            return None; // LB_ERR: no selection
        }
        let len = SendMessageW(list, LB_GETTEXTLEN, Some(WPARAM(index as usize)), None).0 as i32;
        let mut buf = vec![0u16; len as usize + 1];
        SendMessageW(
            list,
            LB_GETTEXT,
            Some(WPARAM(index as usize)),
            Some(LPARAM(buf.as_mut_ptr() as isize)),
        );
        Some(String::from_utf16_lossy(&buf[..len.max(0) as usize]))
    }
}

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        let Some(state) = state_of(hwnd) else {
            return DefWindowProcW(hwnd, message, wparam, lparam);
        };

        match message {
            WM_COMMAND => {
                let notification = ((wparam.0 >> 16) & 0xffff) as u32;
                let control_id = (wparam.0 & 0xffff) as u32;

                if control_id != IDC_LIST as u32 {
                    return LRESULT(0);
                }
                let list = HWND(lparam.0 as _); // the control's own HWND

                match notification {
                    // Selection moved: remember it and refresh the status
                    // line. Cheap reaction, no side effects.
                    LBN_SELCHANGE => {
                        state.selected = selected_text(list).unwrap_or_default();
                        _ = InvalidateRect(Some(hwnd), None, true);
                        LRESULT(0)
                    }
                    // Double-click: the user means "do something with this".
                    // A double click always selects the item first (so
                    // LB_GETCURSEL is already the clicked row) — which is
                    // why the pattern "select on SELCHANGE, act on DBLCLK"
                    // needs no extra bookkeeping.
                    LBN_DBLCLK => {
                        let what = selected_text(list).unwrap_or_default();
                        // The class name is the first word of the entry.
                        let class = what.split_whitespace().next().unwrap_or("");
                        _ = MessageBoxW(
                            Some(hwnd),
                            &HSTRING::from(format!(
                                "You chose the {class} control.\n\n\
                                 In a real app, LBN_DBLCLK is where you \
                                 would open / launch / edit it."
                            )),
                            w!("Double-click"),
                            MB_OK | MB_ICONINFORMATION,
                        );
                        LRESULT(0)
                    }
                    _ => LRESULT(0),
                }
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                let mut rect = RECT::default();
                _ = GetClientRect(hwnd, &mut rect);

                // The status line under the list: just text painted from
                // State (repaint-on-state-change keeps it always current).
                let line = if state.selected.is_empty() {
                    "Nothing selected.".to_string()
                } else {
                    format!("Selected: {}", state.selected)
                };
                let wide = to_wide(&line);
                _ = SetBkMode(hdc, TRANSPARENT);
                _ = TextOutW(
                    hdc,
                    20,
                    286,
                    &wide[..wide.len() - 1], // minus the null terminator
                );
                _ = SetBkMode(hdc, OPAQUE);

                _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_DESTROY => {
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
