# Style guide for all 100 tutorial examples

Every example is a **self-contained crate** — no shared helper library. The
`RegisterClassW` / `CreateWindowExW` / message-loop boilerplate is repeated on
purpose: repetition is how the Win32 boilerplate becomes muscle memory, and it
keeps every example readable in isolation (Petzold tradition).

## Crate layout

```
eNN_name/
├── Cargo.toml
└── src/main.rs
```

`Cargo.toml` (copy this shape, adjust name and features):

```toml
[package]
name = "eNN_name"
version.workspace = true
edition.workspace = true
publish.workspace = true

[dependencies.windows]
workspace = true
features = ["Win32_UI_WindowsAndMessaging"]  # only the namespace features this example needs
```

Run with: `cargo run -p eNN_name` (from the workspace root).

## main.rs shape

```rust
//! eNN — Title in Title Case
//!
//! What you learn:
//! * bullet list of the 1–3 concepts this example teaches
//!
//! New Win32 APIs: `FooW`, `BarW` — one line each on what they do.
//!
//! Run: `cargo run -p eNN_name`

use windows::{Win32::*, core::*};

fn main() {
    unsafe {
        // ... register class, create window, message loop
    }
}

extern "system" fn wndproc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match message {   // WM_* constants are u32 in this crate version
            WM_PAINT => { /* ... */ 0 }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}
```

## Rules

1. **Imports**: one glob per enabled namespace module, e.g.
   `use windows::{Win32::Foundation::*, Win32::Graphics::Gdi::*,
   Win32::System::LibraryLoader::*, Win32::UI::WindowsAndMessaging::*, core::*};`
   — the module list mirrors the example's Cargo.toml feature list. (A single
   `Win32::*` glob only imports module names in windows 0.101, not their
   contents.)
2. **String literals**: `w!("...")` for compile-time UTF-16 (`PCWSTR`),
   `s!("...")` for `PCSTR`. For runtime strings, build a `Vec<u16>` and pass
   `PCWSTR::from_raw(buf.as_ptr())` (keep the Vec alive!) or use `HSTRING`.
3. **Safety**: `fn main()` with an inner `unsafe { }` block — not `unsafe fn`.
   Never `unsafe impl`. Keep `unsafe` scopes reasonably tight.
4. **wndproc** is `unsafe extern "system"` (the `WNDPROC` type requires an
   unsafe fn), matches on `message` (WM constants are `u32`), returns
   `LRESULT` — wrap integer returns as `LRESULT(0)` — and always falls
   through to `DefWindowProcW`.
5. **Window creation defaults** (so examples stay comparable):
   class style `CS_HREDRAW | CS_VREDRAW` (a `WNDCLASS_STYLES` newtype — no
   cast), cursor `LoadCursorW(None, IDC_ARROW).expect("LoadCursorW failed")`
   (`IDC_ARROW` is already a `PCWSTR`); background
   `HBRUSH((COLOR_WINDOW.0 + 1) as _)`; style
   `WS_OVERLAPPEDWINDOW | WS_VISIBLE` (a `WINDOW_STYLE` newtype); ex-style
   `WINDOW_EX_STYLE(0)`; position/size
   `(CW_USEDEFAULT, CW_USEDEFAULT, CW_USEDEFAULT, CW_USEDEFAULT)`.
   `GetModuleHandleW` and `CreateWindowExW` return `Result` — `.expect(...)`
   them. `HMODULE` converts to `HINSTANCE` with `.into()`.
6. **Errors**: for one-shot apps, `debug_assert!` / `.expect(...)` on failures
   is fine and keeps the teaching flow; return `windows::core::Result<()>`
   from main when the example is about error handling. Prefer `.ok()?` when a
   call returns a `Result`.
7. **Comments**: English, address the reader as "you", explain the *why* of
   every flag or non-obvious parameter. Target density: a comment per logical
   step, not per line.
8. **No dependencies** other than the `windows` crate (exception: the two
   chapter-10 examples that use `windows-window` / `windows-webview`).
9. **Feature list**: features are namespace paths, not C header names —
   `Win32_UI_WindowsAndMessaging` (winuser.h), `Win32_Graphics_Gdi` (wingdi.h),
   `Win32_UI_Controls` (commctrl.h), `Win32_UI_Controls_Dialogs` (commdlg.h),
   `Win32_Graphics_Dwm` (dwmapi.h), `Win32_UI_Shell` (shellapi/shlobj_core),
   `Win32_System_Diagnostics_ToolHelp` (tlhelp32.h), `Win32_System_Registry`
   (winreg.h), ... Enable the module of every API you call; a struct can need
   more than its "home" module (e.g. `WNDCLASSW` also needs
   `Win32_Graphics_Gdi` because of its `HBRUSH` field). When unsure, grep the
   crate source (`~/.cargo/registry/src/*/windows-0.101.0/src/Windows/Win32`)
   — never guess.
10. **Verifying API usage**: every example must compile
    (`cargo build -p eNN_name`) before it counts as done.

## Crate-version idioms (windows 0.101, verified by CI)

* The import is `use windows::{Win32::*, core::*};` — don't forget the
  closing `}`.
* `BOOL` (and some other returns) are `#[must_use]`: when you ignore the
  result, write `_ = SomeCall(...);` — the project builds with zero
  warnings.
* **Constant types**: flag families are newtypes (`WINDOW_STYLE`,
  `MESSAGEBOX_STYLE`, `WNDCLASS_STYLES`, `DRAW_TEXT_FORMAT`, `VIRTUAL_KEY`,
  ...). Same-family constants OR with `|` and go straight into the matching
  parameter — **no `as u32` cast**. Mixed families (e.g. `WS_*` with `ES_*`
  in one style word) go through the raw `.0` values:
  `WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | ES_MULTILINE as u32)`.
  `WM_*`/`CB_*`/`LB_*`/`TBM_*` message ids are plain `u32`.
* **GDI object handles** (`HFONT`, `HPEN`, `HBRUSH`, `HBITMAP`, `HBRUSH`)
  are distinct pointer types, but `SelectObject`/`DeleteObject` take
  `HGDIOBJ` (`*mut c_void`): cast with `font as HGDIOBJ`.
* Handles are newtypes over raw pointers (`HWND(*mut c_void)`): test with
  `.is_invalid()` (HWND/HMENU/HDC/...), not `.is_null()`; null handles are
  `None` in `Option`-taking parameters. `WPARAM`/`LPARAM` are newtypes too:
  unpack with `.0` before arithmetic or bit tests.
* Stock ids: `IDC_ARROW` and `IDI_APPLICATION` are already `PCWSTR`
  ordinals — pass them directly: `LoadCursorW(None, IDC_ARROW)`.
* Background brush: `HBRUSH((COLOR_WINDOW.0 + 1) as _)` (`COLOR_WINDOW`
  is a `SYS_COLOR_INDEX` newtype).
* Class styles: `style: CS_HREDRAW | CS_VREDRAW`.
* `MessageBoxW` flags: `MB_OK | MB_ICONINFORMATION` (a
  `MESSAGEBOX_STYLE`). Its `IDOK`/`IDYES`/... results are a
  `MESSAGEBOX_RESULT` newtype — use `.0` when comparing with plain ints.
* `GetModuleHandleW(PCWSTR::null())` returns `Result<HMODULE>` —
  `.expect(...)` it and `.into()` where an `HINSTANCE` is wanted.
* `GetMessageW(...).0 > 0` — BOOL newtype, dereference with `.0`.
* No `RGB()` macro exists: define
  `fn rgb(r: u8, g: u8, b: u8) -> COLORREF { COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16)) }`
  (`COLORREF` is a newtype).
* Runtime strings: `HSTRING::from(format!(...))` works wherever a
  `Param<PCWSTR>` is accepted; `TextOutW`/`DrawTextW`/`GetWindowTextW` take
  **slices** in 0.101, so pass the buffer directly (minus the NUL
  terminator): `TextOutW(hdc, x, y, &wide[..wide.len() - 1]);` — and
  `DrawTextW` needs `&mut`, so declare the buffer `let mut wide` and hoist
  the length first.
* Patterns in `match` can't contain field access — but newtype constants
  ARE legal patterns when the scrutinee has that type:
  `match VIRTUAL_KEY(wparam.0 as u16) { VK_RETURN => ..., VK_ESCAPE => ... }`.
  For a mismatched scrutinee use an arm guard:
  `_ if wparam.0 as u16 == VK_ESCAPE.0`.
* **A constant "doesn't exist"?** Each constant lives in the namespace
  module of the C header that defines it first, which is not always where
  you expect — and a few (like `TBM_GETPOS`, = `WM_USER`, or
  `HINST_COMMCTRL`, = -1) are simply missing from windows-rs 0.101: define
  them locally with a comment. Grep the crate source
  (`grep -rn "pub const NAME" ~/.cargo/registry/src/*/windows-0.101.0/src/Windows/Win32`)
  and enable that module's feature, with a comment in Cargo.toml saying why.
* `SendMessageW` takes `Option<WPARAM>`/`Option<LPARAM>`: pass `None` for
  zero, `Some(WPARAM(n))` otherwise, and read the `LRESULT` result through
  `.0`. `PostMessageW` takes bare `WPARAM(n)`/`LPARAM(n)`.
* There is no `GET_X_LPARAM`: define
  `fn mouse_pos(lparam: LPARAM) -> (i32, i32) { ((lparam.0 & 0xffff) as i16 as i32, ((lparam.0 >> 16) & 0xffff) as i16 as i32) }`
  (through `i16`, the coordinates are signed).

## The window-state pattern (introduced in e13, deepened in e65)

Any example that must remember something uses this — never `static mut`:

```rust
#[derive(Default)]
struct State { /* plain Rust data */ }

// in main, right after CreateWindowExW:
let state = Box::into_raw(Box::<State>::default());
SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize);

unsafe fn state_of(hwnd: HWND) -> Option<&'static mut State> {
    unsafe {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State;
        (!ptr.is_null()).then(|| &mut *ptr)
    }
}

// first lines of wndproc:
let Some(state) = state_of(hwnd) else {
    return DefWindowProcW(hwnd, message, wparam, lparam);
};

// in WM_DESTROY, before PostQuitMessage:
let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State;
if !ptr.is_null() {
    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
    drop(Box::from_raw(ptr));
}
```

Messages that arrive during `CreateWindowExW` (before the pointer is
attached) take the default path. If an example needs state during
creation (e.g. to create child controls in `WM_CREATE`), create the
children in `main` after attaching the state instead, or pass the pointer
through `CreateWindowExW`'s `lpparam` and attach it in `WM_NCCREATE`
(e65 demonstrates that variant).

## Working rules

* Run cargo from the workspace root using an absolute path:
  `cd "<abs path>/004_windows-rs_tutorial" && cargo build -p eNN_name`.
  Do not navigate with relative `cd ..` chains.
* Do not run the built executables: they are GUI programs that block on a
  message loop and open windows on the user's desktop. "It compiles with
  zero warnings" is the verification bar; say so honestly in your report
  and flag any runtime behavior you are unsure of.
* Fix problems with targeted edits to the one file concerned. No bulk
  `sed`/regex rewrites across multiple files.
