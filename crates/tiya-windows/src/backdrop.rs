//! Windows 10/11 borderless work-area sizing (above taskbar) and dark-blur backdrop capture.

/// Position and size a borderless window to fill the current monitor's work area
/// (full screen without covering or going below the Windows taskbar).
/// Returns `(left, top, width, height)` of the work area.
pub fn fit_window_to_work_area(raw_hwnd: u64) -> Option<(i32, i32, i32, i32)> {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        use std::mem::size_of;
        use windows::Win32::Foundation::HWND;
        use windows::Win32::Graphics::Gdi::{
            GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            SetWindowPos, HWND_TOP, SWP_FRAMECHANGED, SWP_SHOWWINDOW,
        };

        if raw_hwnd == 0 {
            return None;
        }
        let hwnd = HWND(raw_hwnd as *mut c_void);

        unsafe {
            let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(hmon, &mut info).as_bool() {
                let r = info.rcWork;
                let w = (r.right - r.left).max(640);
                let h = (r.bottom - r.top).max(480);
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOP),
                    r.left,
                    r.top,
                    w,
                    h,
                    SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                );
                return Some((r.left, r.top, w, h));
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = raw_hwnd;
    }
    None
}

/// Center and resize a borderless window to a clean windowed size inside the current monitor's work area.
pub fn restore_windowed_bounds(
    raw_hwnd: u64,
    target_w: i32,
    target_h: i32,
) -> Option<(i32, i32, i32, i32)> {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        use std::mem::size_of;
        use windows::Win32::Foundation::HWND;
        use windows::Win32::Graphics::Gdi::{
            GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            SetWindowPos, HWND_TOP, SWP_FRAMECHANGED, SWP_SHOWWINDOW,
        };

        if raw_hwnd == 0 {
            return None;
        }
        let hwnd = HWND(raw_hwnd as *mut c_void);

        unsafe {
            let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(hmon, &mut info).as_bool() {
                let r = info.rcWork;
                let work_w = (r.right - r.left).max(640);
                let work_h = (r.bottom - r.top).max(480);
                let w = target_w.min((work_w as f32 * 0.85) as i32).max(640);
                let h = target_h.min((work_h as f32 * 0.85) as i32).max(480);
                let x = r.left + (work_w - w) / 2;
                let y = r.top + (work_h - h) / 2;
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOP),
                    x,
                    y,
                    w,
                    h,
                    SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                );
                return Some((x, y, w, h));
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (raw_hwnd, target_w, target_h);
    }
    None
}

/// Capture the desktop region `(x, y, w, h)`, downsample, blur, and darken it into an RGBA8
/// frosted-glass backdrop so `wgpu` DX12 renders a true dark-blurred transparent look.
pub fn capture_blurred_backdrop(x: i32, y: i32, w: i32, h: i32) -> Option<(u32, u32, Vec<u8>)> {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        use std::mem::size_of;
        use windows::Win32::Graphics::Gdi::{
            BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
            GetDIBits, ReleaseDC, SelectObject, StretchBlt, BITMAPINFO, BITMAPINFOHEADER,
            BI_RGB, DIB_RGB_COLORS, HALFTONE, SetStretchBltMode, SRCCOPY,
        };

        if w <= 0 || h <= 0 {
            return None;
        }

        // Downsample 4x for fast, silky Gaussian-like blur
        let bw = (w / 4).clamp(64, 640);
        let bh = (h / 4).clamp(48, 360);

        unsafe {
            let screen_dc = GetDC(None);
            if screen_dc.is_invalid() {
                return None;
            }
            let full_dc = CreateCompatibleDC(Some(screen_dc));
            let small_dc = CreateCompatibleDC(Some(screen_dc));
            let full_bmp = CreateCompatibleBitmap(screen_dc, w, h);
            let small_bmp = CreateCompatibleBitmap(screen_dc, bw, bh);

            let old_full = SelectObject(full_dc, full_bmp.into());
            let old_small = SelectObject(small_dc, small_bmp.into());

            let _ = BitBlt(full_dc, 0, 0, w, h, Some(screen_dc), x, y, SRCCOPY);
            let _ = SetStretchBltMode(small_dc, HALFTONE);
            let _ = StretchBlt(small_dc, 0, 0, bw, bh, Some(full_dc), 0, 0, w, h, SRCCOPY);

            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: bw,
                    biHeight: -bh, // top-down
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };

            let mut pixels = vec![0u8; (bw * bh * 4) as usize];
            let lines = GetDIBits(
                small_dc,
                small_bmp,
                0,
                bh as u32,
                Some(pixels.as_mut_ptr() as *mut c_void),
                &mut bmi,
                DIB_RGB_COLORS,
            );

            let _ = SelectObject(full_dc, old_full);
            let _ = SelectObject(small_dc, old_small);
            let _ = DeleteObject(full_bmp.into());
            let _ = DeleteObject(small_bmp.into());
            let _ = DeleteDC(full_dc);
            let _ = DeleteDC(small_dc);
            let _ = ReleaseDC(None, screen_dc);

            if lines == 0 {
                return None;
            }

            // Convert BGRA -> RGBA and apply 2-pass box blur + dark frosted tint
            for px in pixels.chunks_exact_mut(4) {
                px.swap(0, 2);
                px[3] = 255;
            }

            let uw = bw as usize;
            let uh = bh as usize;
            let mut tmp = pixels.clone();
            for _pass in 0..3 {
                for py in 1..(uh - 1) {
                    for px in 1..(uw - 1) {
                        let idx = (py * uw + px) * 4;
                        for c in 0..3 {
                            let sum = pixels[((py - 1) * uw + (px - 1)) * 4 + c] as u32
                                + pixels[((py - 1) * uw + px) * 4 + c] as u32
                                + pixels[((py - 1) * uw + (px + 1)) * 4 + c] as u32
                                + pixels[(py * uw + (px - 1)) * 4 + c] as u32
                                + pixels[idx + c] as u32
                                + pixels[(py * uw + (px + 1)) * 4 + c] as u32
                                + pixels[((py + 1) * uw + (px - 1)) * 4 + c] as u32
                                + pixels[((py + 1) * uw + px) * 4 + c] as u32
                                + pixels[((py + 1) * uw + (px + 1)) * 4 + c] as u32;
                            tmp[idx + c] = (sum / 9) as u8;
                        }
                    }
                }
                std::mem::swap(&mut pixels, &mut tmp);
            }

            // Apply light frosted-glass blur with soft transparency
            for px in pixels.chunks_exact_mut(4) {
                px[0] = ((px[0] as f32 * 0.80) + 28.0).min(255.0) as u8;
                px[1] = ((px[1] as f32 * 0.80) + 30.0).min(255.0) as u8;
                px[2] = ((px[2] as f32 * 0.82) + 34.0).min(255.0) as u8;
                px[3] = 205;
            }

            return Some((bw as u32, bh as u32, pixels));
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (x, y, w, h);
        None
    }
}
