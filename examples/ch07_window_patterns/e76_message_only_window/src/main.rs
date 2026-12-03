//! e76 — Message-Only Windows: HWND_MESSAGE, the invisible mailboxes
//!
//! What you learn:
//! * A **message-only window**: created like any other, except its parent
//!   is `HWND_MESSAGE` (the pseudo-handle -3). Such a window is never
//!   visible, never receives user input, is skipped by window
//!   enumeration — but it HAS a wndproc and a message queue slot, so it
//!   receives everything you `PostMessage`/`SendMessage` to it.
//! * Why that combination is gold: a window is the cheapest way to give a
//!   *thing* an addressable message loop. Classic uses:
//!     - **hotkey sinks** — RegisterHotKey targets a window you don't
//!       want visible (e19 could have used one);
//!     - **device notifications** — RegisterDeviceNotification requires
//!       an HWND or a service handle;
//!     - **worker-thread mailboxes** — a thread + message-only window is
//!       a ready-made actor: PostMessage in, wndproc reacts, no locks.
//! * Cross-window posting from a **WM_TIMER** on the main window: every
//!   tick the visible window posts a WM_APP+n message to the invisible
//!   one, whose wndproc `println!`s it — watch the console, not the
//!   screen (well, both: the main window also counts).
//! * What message-only windows DON'T get: broadcasts (HWND_BROADCAST
//!   skips them), anything input-related, and visibility — by design.
//!
//! Every 500ms the main window posts to the mailbox; the console prints
//! each delivery. Close the window to stop the chatter.
//!
//! New Win32 APIs: `HWND_MESSAGE` (the pseudo-parent), `SetTimer`,
//! `WM_TIMER`, `PostMessageW` across windows.
//!
//! Run: `cargo run -p e76_message_only_window`

use windows::{
    Win32::Foundation::*, Win32::Graphics::Gdi::*, Win32::System::LibraryLoader::*,
    Win32::UI::WindowsAndMessaging::*, core::*,
};

/// Mailbox message kinds — the WM_APP range again, as in e70/e71.
const WM_APP_PING: u32 = WM_APP + 1;
const WM_APP_NOTE: u32 = WM_APP + 2;

const TIMER_ID: usize = 1;
const TICK_MS: u32 = 500;

#[derive(Default)]
struct State {
    /// The invisible worker's HWND — needed as the post target.
    worker: HWND,
    /// How many messages we have posted so far.
    sent: u32,
}

fn main() {
    unsafe {
        let instance = GetModuleHandleW(PCWSTR::null()).expect("GetModuleHandleW failed");

        // ---- Class 1: the message-only mailbox ------------------------
        // An ordinary class — nothing about "message-only" lives here;
        // the magic is entirely in CreateWindowExW's parent argument.
        let worker_class = WNDCLASSW {
            lpfnWndProc: Some(worker_wndproc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).expect("LoadCursorW failed"),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as _),
            lpszClassName: w!("e76_worker"),
            ..Default::default() // no styles: it will never paint
        };
        debug_assert!(RegisterClassW(&worker_class) != 0);

        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).expect("LoadCursorW failed"),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as _),
            lpszClassName: w!("e76_class"),
            style: CS_HREDRAW | CS_VREDRAW,
            ..Default::default()
        };
        debug_assert!(RegisterClassW(&wc) != 0);

        // ---- The mailbox FIRST, so WM_CREATE of the main window can
        // stash its handle in state (the main window needs a post target
        // from its very first timer tick).
        let worker = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("e76_worker"),
            w!("invisible mailbox"), // name findable via FindWindowEx
            WINDOW_STYLE(0),         // no styles — it never shows anything
            0,
            0,
            0,
            0,                  // position/size meaningless for a window never drawn
            Some(HWND_MESSAGE), // <-- THE line: parent = pseudo-handle -3
            None,
            Some(instance.into()),
            None,
        )
        .expect("CreateWindowExW failed");

        let state = Box::into_raw(Box::new(State { worker, sent: 0 }));

        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("e76_class"),
            w!("e76 · Message-Only Window — watch the console"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            560,
            300,
            None,
            None,
            Some(instance.into()),
            Some(state as *const _),
        )
        .expect("CreateWindowExW failed");
        if hwnd.is_invalid() {
            drop(Box::from_raw(state));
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

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match message {
            WM_NCCREATE => {
                let cs = lparam.0 as *const CREATESTRUCTW;
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, (*cs).lpCreateParams as isize);
                DefWindowProcW(hwnd, message, wparam, lparam)
            }

            WM_CREATE => {
                // The metronome: one WM_TIMER per TICK_MS on this window.
                _ = SetTimer(Some(hwnd), TIMER_ID, TICK_MS, None);
                LRESULT(0)
            }

            WM_TIMER => {
                if wparam.0 == TIMER_ID
                    && let Some(state) = state_of(hwnd)
                    && !state.worker.is_invalid()
                {
                    state.sent += 1;
                    // Alternate the message id so the mailbox's
                    // match arms both get exercise. POST (async)
                    // not SEND: the point of a mailbox is that the
                    // sender never waits.
                    let msg = if state.sent % 2 == 1 {
                        WM_APP_PING
                    } else {
                        WM_APP_NOTE
                    };
                    _ = PostMessageW(
                        Some(state.worker),
                        msg,
                        WPARAM(state.sent as usize),
                        LPARAM(state.sent as isize * TICK_MS as isize),
                    );
                    _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }

            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                _ = GetClientRect(hwnd, &mut rc);

                if let Some(state) = state_of(hwnd) {
                    let mut wide = to_wide(&format!(
                        "posted {} messages to the invisible mailbox\n\
                         (console shows each delivery — WM_PAINT here is just the scoreboard)\n\n\
                         the mailbox: parent HWND_MESSAGE, no styles, no pixels,\n\
                         but a fully functioning wndproc for posted messages.",
                        state.sent
                    ));
                    _ = SetBkMode(hdc, TRANSPARENT);
                    let wide_len = wide.len() - 1; // drop the NUL from the length
                    DrawTextW(
                        hdc,
                        &mut wide[..wide_len],
                        &mut rc,
                        DT_CENTER | DT_VCENTER | DT_WORDBREAK,
                    );
                }

                _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }

            WM_NCDESTROY => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State;
                if !ptr.is_null() {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Box::from_raw(ptr));
                }
                DefWindowProcW(hwnd, message, wparam, lparam)
            }

            WM_DESTROY => {
                _ = KillTimer(Some(hwnd), TIMER_ID);
                PostQuitMessage(0);
                LRESULT(0)
            }

            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}

// ======================================================================
// The message-only window's procedure — a full wndproc for a window
// nobody will ever see.
// ======================================================================
unsafe extern "system" fn worker_wndproc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        // Same `as i32` cast as every other wndproc — our WM_APP+n
        // constants are i32, like all WM_* constants in this crate.
        match message {
            WM_APP_PING => {
                println!(
                    "[mailbox] PING  #{} ({} ms since start)",
                    wparam.0, lparam.0
                );
                LRESULT(0)
            }
            WM_APP_NOTE => {
                println!(
                    "[mailbox] NOTE  #{} ({} ms since start) — same queue, different id",
                    wparam.0, lparam.0
                );
                LRESULT(0)
            }
            WM_DESTROY => {
                // No PostQuitMessage here! That would end the whole
                // thread's message loop while the main window lives.
                // Quit messages belong to exactly one window: the main one.
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}
