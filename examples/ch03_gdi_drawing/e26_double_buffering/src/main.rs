//! e26 — Double Buffering: draw offscreen, blit once
//!
//! What you learn:
//! * The three-step recipe: `CreateCompatibleDC` (a scratch DC) +
//!   `CreateCompatibleBitmap` (its pixel buffer, sized to the client
//!   area) + `BitBlt` (copy the finished frame to the screen in one go)
//! * The classic trap: `CreateCompatibleBitmap(hdc_of_memory_dc, ...)`
//!   yields a 1×1 *monochrome* bitmap. The bitmap must be compatible
//!   with the SCREEN (`hdc`), while it gets *selected* into the memory DC
//! * `WM_ERASEBKGND` → return 1 = "I erased it myself". The default
//!   handler fills the window with the class brush — that's the white
//!   flash you see without this
//! * Why flicker disappears: without buffering, every primitive lands on
//!   the visible screen (the user watches half-drawn frames between the
//!   erase and the last shape). With buffering, the only visible
//!   operation is a single BitBlt of a finished frame
//! * Full cleanup discipline: old bitmap out of the DC before
//!   `DeleteObject(bitmap)`, then `DeleteDC` for DCs created with
//!   CreateCompatibleDC (never ReleaseDC those!)
//!
//! Resize this window aggressively — e04/e13 under the same abuse show
//! the flicker this example doesn't have.
//!
//! New Win32 APIs: `CreateCompatibleDC`, `CreateCompatibleBitmap`,
//! `BitBlt`, `DeleteDC` (all wingdi).
//!
//! Run: `cargo run -p e26_double_buffering`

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
            // The class brush would only ever paint invisibly (we handle
            // WM_ERASEBKGND), so it stays as a never-used default.
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as _),
            lpszClassName: w!("e26_class"),
            style: CS_HREDRAW | CS_VREDRAW,
            ..Default::default()
        };
        debug_assert!(RegisterClassW(&wc) != 0);

        let _hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("e26_class"),
            w!("e26 · Double Buffering (resize me hard)"),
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

fn rgb(red: u8, green: u8, blue: u8) -> COLORREF {
    COLORREF((red as u32) | ((green as u32) << 8) | ((blue as u32) << 16))
}

/// The "document": draw the whole scene into any DC/size given. Being
/// size-driven (rather than fixed) is what makes resize reflow for free.
unsafe fn draw_scene(hdc: HDC, w: i32, h: i32) {
    unsafe {
        // 1) Erase OUR way, into the offscreen buffer: a vertical
        //    gradient faked with 64 solid bands (GradientFill would also
        //    work; bands keep the example dependency-free and show the
        //    create/fill/delete etiquette in a loop).
        let bands = 64;
        for i in 0..bands {
            let t = i as f32 / bands as f32;
            let color = rgb(
                (240.0 - 60.0 * t) as u8,
                (244.0 - 44.0 * t) as u8,
                (252.0 - 28.0 * t) as u8,
            );
            let top = i * h / bands;
            let bottom = (i + 1) * h / bands;
            let brush = CreateSolidBrush(color);
            _ = FillRect(
                hdc,
                &RECT {
                    left: 0,
                    top,
                    right: w,
                    bottom,
                },
                brush,
            );
            _ = DeleteObject(brush.into());
        }

        // 2) Content: circles, diagonals, text — straight GDI as usual.
        let pen = CreatePen(PS_SOLID, 2, rgb(0x30, 0x60, 0xB0));
        let old_pen = SelectObject(hdc, pen.into());
        let brush = CreateSolidBrush(rgb(0xE0, 0xB0, 0x40));
        let old_brush = SelectObject(hdc, brush.into());
        for i in 0..6 {
            let d = 30 + i * 14;
            _ = Ellipse(hdc, 20 + i * 12, h - 30 - d, 20 + i * 12 + d, h - 30);
        }
        SelectObject(hdc, GetStockObject(NULL_BRUSH));
        for i in 0..12 {
            _ = Ellipse(
                hdc,
                w / 2 - i * 28,
                h / 2 - i * 16,
                w / 2 + i * 28,
                h / 2 + i * 16,
            );
        }
        SelectObject(hdc, old_pen);
        SelectObject(hdc, old_brush);
        _ = DeleteObject(pen.into());
        _ = DeleteObject(brush.into());

        _ = SetBkMode(hdc, TRANSPARENT);
        _ = SetTextColor(hdc, rgb(0x40, 0x40, 0x40));
        _ = TextOutW(
            hdc,
            12,
            10,
            w!("drawn entirely offscreen, blitted once — no flicker").as_wide(),
        );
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
            // "Erase background? Already did." Returning 1 (nonzero)
            // claims the erase is handled, so DefWindowProcW never gets
            // to splash the class brush on screen between our paints.
            // This single line kills half the flicker; the offscreen
            // buffer kills the other half.
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);

                let mut rc = RECT::default();
                _ = GetClientRect(hwnd, &mut rc);
                let (w, h) = (rc.right, rc.bottom);

                if w > 0 && h > 0 {
                    // A memory DC starts out 1×1 monochrome — it has no
                    // pixels of its own until we lend it a bitmap.
                    let memdc = CreateCompatibleDC(Some(hdc));
                    // THE trap: compatible with the *screen* (hdc), not
                    // with memdc — or you get a 1×1 monochrome surface.
                    let bitmap = CreateCompatibleBitmap(hdc, w, h);
                    let old_bitmap = SelectObject(memdc, bitmap.into());

                    draw_scene(memdc, w, h);

                    // One visible operation for the whole frame. SRCCOPY =
                    // plain source-to-destination copy.
                    _ = BitBlt(hdc, 0, 0, w, h, Some(memdc), 0, 0, SRCCOPY);

                    // Take our bitmap out before deleting it (a selected
                    // object can't be deleted), then destroy the DC.
                    SelectObject(memdc, old_bitmap);
                    _ = DeleteObject(bitmap.into());
                    _ = DeleteDC(memdc);
                }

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
