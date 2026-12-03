//! Windows 10/11 DWM dark translucent blur (Acrylic / Mica) backdrop support.

/// Enable Windows 11 Acrylic / dark blur-behind backdrop on a raw `HWND` (`u64`).
/// Safe no-op on unsupported OS versions or non-Windows platforms.
pub fn enable_dark_blur_backdrop(raw_hwnd: u64) {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        use windows::Win32::Foundation::HWND;
        use windows::Win32::Graphics::Dwm::{
            DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWINDOWATTRIBUTE,
        };
        use windows::Win32::UI::Controls::MARGINS;

        if raw_hwnd == 0 {
            return;
        }
        let hwnd = HWND(raw_hwnd as *mut c_void);

        unsafe {
            // Extend glass frame across entire client area so transparency + blur composes cleanly
            let margins = MARGINS {
                cxLeftWidth: -1,
                cxRightWidth: -1,
                cyTopHeight: -1,
                cyBottomHeight: -1,
            };
            let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);

            // DWMWA_USE_IMMERSIVE_DARK_MODE = 20
            let dark: i32 = 1;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWINDOWATTRIBUTE(20),
                &dark as *const i32 as *const c_void,
                std::mem::size_of::<i32>() as u32,
            );

            // DWMWA_SYSTEMBACKDROP_TYPE = 38, DWMSBT_TRANSIENTWINDOW (Acrylic) = 3
            let acrylic: i32 = 3;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWINDOWATTRIBUTE(38),
                &acrylic as *const i32 as *const c_void,
                std::mem::size_of::<i32>() as u32,
            );
        }
    }
    #[cfg(not(windows))]
    {
        let _ = raw_hwnd;
    }
}
