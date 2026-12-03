//! Windows 10/11 DWM dark translucent blur (Acrylic) backdrop support.

/// Enable Windows 10/11 dark Acrylic blur-behind backdrop on a raw `HWND` (`u64`).
/// Safe no-op on unsupported OS versions or non-Windows platforms.
pub fn enable_dark_blur_backdrop(raw_hwnd: u64) {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        use windows::core::PCSTR;
        use windows::Win32::Foundation::HWND;
        use windows::Win32::Graphics::Dwm::{
            DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWINDOWATTRIBUTE,
        };
        use windows::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
        use windows::Win32::UI::Controls::MARGINS;

        if raw_hwnd == 0 {
            return;
        }
        let hwnd = HWND(raw_hwnd as *mut c_void);

        unsafe {
            // 1. Extend DWM frame across the entire borderless window
            let margins = MARGINS {
                cxLeftWidth: -1,
                cxRightWidth: -1,
                cyTopHeight: -1,
                cyBottomHeight: -1,
            };
            let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);

            // 2. Dark mode attribute (DWMWA_USE_IMMERSIVE_DARK_MODE = 20)
            let dark: i32 = 1;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWINDOWATTRIBUTE(20),
                &dark as *const i32 as *const c_void,
                std::mem::size_of::<i32>() as u32,
            );

            // 3. Windows 11 Acrylic system backdrop (DWMWA_SYSTEMBACKDROP_TYPE = 38, DWMSBT_TRANSIENTWINDOW = 3)
            let acrylic: i32 = 3;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWINDOWATTRIBUTE(38),
                &acrylic as *const i32 as *const c_void,
                std::mem::size_of::<i32>() as u32,
            );

            // 4. SetWindowCompositionAttribute (ACCENT_ENABLE_ACRYLICBLURBEHIND = 4) for broad Win10/11 blur
            #[repr(C)]
            struct AccentPolicy {
                accent_state: u32,
                accent_flags: u32,
                gradient_color: u32, // AABBGGRR
                animation_id: u32,
            }
            #[repr(C)]
            struct WindowCompositionAttribData {
                attrib: u32,
                pv_data: *mut c_void,
                cb_data: usize,
            }

            if let Ok(user32) = GetModuleHandleA(PCSTR(b"user32.dll\0".as_ptr())) {
                if let Some(proc_addr) =
                    GetProcAddress(user32, PCSTR(b"SetWindowCompositionAttribute\0".as_ptr()))
                {
                    type SetWcaFn =
                        unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> i32;
                    let set_wca: SetWcaFn = std::mem::transmute(proc_addr);
                    let mut policy = AccentPolicy {
                        accent_state: 4,             // ACCENT_ENABLE_ACRYLICBLURBEHIND
                        accent_flags: 2,
                        gradient_color: 0xB810_0C08, // ~72% dark obsidian tint (AABBGGRR)
                        animation_id: 0,
                    };
                    let mut data = WindowCompositionAttribData {
                        attrib: 19, // WCA_ACCENT_POLICY
                        pv_data: &mut policy as *mut AccentPolicy as *mut c_void,
                        cb_data: std::mem::size_of::<AccentPolicy>(),
                    };
                    let _ = set_wca(hwnd, &mut data);
                }
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = raw_hwnd;
    }
}
