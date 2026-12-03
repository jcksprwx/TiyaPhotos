//! Windows multi-monitor enumeration and system theme detection.

/// Bounds of a connected display monitor in virtual desktop coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorInfo {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub is_primary: bool,
}

/// Enumerate connected display monitors on Windows.
pub fn list_monitors() -> Vec<MonitorInfo> {
    #[cfg(windows)]
    {
        use std::mem::size_of;
        use windows::core::BOOL;
        use windows::Win32::Foundation::{LPARAM, RECT};
        use windows::Win32::Graphics::Gdi::{
            EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
        };

        const MONITORINFOF_PRIMARY: u32 = 1;

        unsafe extern "system" fn enum_cb(
            hmon: HMONITOR,
            _hdc: HDC,
            _rect: *mut RECT,
            lparam: LPARAM,
        ) -> BOOL {
            let out = unsafe { &mut *(lparam.0 as *mut Vec<MonitorInfo>) };
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if unsafe { GetMonitorInfoW(hmon, &mut info) }.as_bool() {
                let r = info.rcMonitor;
                out.push(MonitorInfo {
                    left: r.left,
                    top: r.top,
                    width: r.right - r.left,
                    height: r.bottom - r.top,
                    is_primary: (info.dwFlags & MONITORINFOF_PRIMARY) != 0,
                });
            }
            BOOL(1)
        }

        let mut monitors = Vec::new();
        let ptr = (&mut monitors as *mut Vec<MonitorInfo>) as isize;
        unsafe {
            let _ = EnumDisplayMonitors(None, None, Some(enum_cb), LPARAM(ptr));
        }
        monitors
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// Detect whether Windows 10/11 AppsUseLightTheme is disabled (dark mode active).
pub fn is_windows_dark_mode() -> bool {
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::System::Registry::{
            RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD,
        };

        let subkey: Vec<u16> = OsStr::new(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
        )
        .encode_wide()
        .chain(Some(0))
        .collect();
        let val_name: Vec<u16> = OsStr::new("AppsUseLightTheme")
            .encode_wide()
            .chain(Some(0))
            .collect();

        let mut data: u32 = 0;
        let mut size: u32 = std::mem::size_of::<u32>() as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                PCWSTR(val_name.as_ptr()),
                RRF_RT_REG_DWORD,
                None,
                Some(&mut data as *mut u32 as *mut std::ffi::c_void),
                Some(&mut size),
            )
        };
        if status.is_ok() {
            return data == 0;
        }
    }
    true
}
