//! Per-user (HKCU) Windows 10/11 file associations, Open With, Default Apps, and Explorer context menu.

use std::path::Path;
use tiya_core::{TiyaError, TiyaResult};

pub const PROG_ID: &str = "TiyaPhotos.Image";
pub const APP_NAME: &str = "Tiya Photos";
pub const PUBLISHER: &str = "Tiya Software";

/// Image extensions registered by Tiya Photos.
pub const REGISTERED_EXTENSIONS: &[&str] = &[
    ".jpg", ".jpeg", ".png", ".bmp", ".gif", ".tif", ".tiff", ".webp", ".heic", ".heif", ".avif",
    ".svg", ".ico", ".psd", ".dds", ".arw", ".cr2", ".cr3", ".nef", ".raf", ".dng",
];

/// Format the command string used by Windows Shell Open / Open With.
pub fn format_open_command(exe_path: &Path) -> String {
    format!("\"{}\" \"%1\"", exe_path.display())
}

#[cfg(windows)]
mod win_impl {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
    };
    use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    fn set_hkcu_sz(subkey: &str, value_name: Option<&str>, data: &str) -> TiyaResult<()> {
        let subkey_w = to_wide(subkey);
        let mut hkey = HKEY::default();
        let status = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey_w.as_ptr()),
                Some(0),
                None,
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                None,
                &mut hkey,
                None,
            )
        };
        if status.is_err() {
            return Err(TiyaError::Platform(format!(
                "RegCreateKeyExW failed for {subkey}: {status:?}"
            )));
        }

        let name_w = value_name.map(to_wide);
        let data_w = to_wide(data);
        let byte_slice =
            unsafe { std::slice::from_raw_parts(data_w.as_ptr() as *const u8, data_w.len() * 2) };

        let set_res = unsafe {
            RegSetValueExW(
                hkey,
                name_w.as_ref().map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr())),
                Some(0),
                REG_SZ,
                Some(byte_slice),
            )
        };
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        if set_res.is_err() {
            return Err(TiyaError::Platform(format!(
                "RegSetValueExW failed for {subkey}: {set_res:?}"
            )));
        }
        Ok(())
    }

    pub fn register_hkcu(exe_path: &Path) -> TiyaResult<()> {
        let cmd = format_open_command(exe_path);
        let icon = format!("\"{}\",0", exe_path.display());

        // 1. ProgID for TiyaPhotos.Image
        set_hkcu_sz(&format!("Software\\Classes\\{PROG_ID}"), None, "Tiya Photos Image")?;
        set_hkcu_sz(
            &format!("Software\\Classes\\{PROG_ID}\\DefaultIcon"),
            None,
            &icon,
        )?;
        set_hkcu_sz(
            &format!("Software\\Classes\\{PROG_ID}\\shell\\open\\command"),
            None,
            &cmd,
        )?;

        // 2. Applications\TiyaPhotos.exe (ensures clean "Tiya Photos" name & Open With on HEIC/HEIF/AVIF)
        let app_key = "Software\\Classes\\Applications\\TiyaPhotos.exe";
        set_hkcu_sz(app_key, Some("FriendlyAppName"), APP_NAME)?;
        set_hkcu_sz(&format!("{app_key}\\DefaultIcon"), None, &icon)?;
        set_hkcu_sz(&format!("{app_key}\\shell\\open\\command"), None, &cmd)?;

        // 3. OpenWithProgids + SupportedTypes + Default Apps Capabilities
        let cap_base = format!("Software\\{PUBLISHER}\\{APP_NAME}\\Capabilities");
        set_hkcu_sz(&cap_base, Some("ApplicationName"), APP_NAME)?;
        set_hkcu_sz(
            &cap_base,
            Some("ApplicationDescription"),
            "Premium Native Rust Photo Viewer, Gallery & Organizer",
        )?;

        for ext in REGISTERED_EXTENSIONS {
            set_hkcu_sz(
                &format!("Software\\Classes\\{ext}\\OpenWithProgids"),
                Some(PROG_ID),
                "",
            )?;
            set_hkcu_sz(&format!("{app_key}\\SupportedTypes"), Some(ext), "")?;
            set_hkcu_sz(&format!("{cap_base}\\FileAssociations"), Some(ext), PROG_ID)?;
        }

        set_hkcu_sz(
            "Software\\RegisteredApplications",
            Some(APP_NAME),
            &cap_base,
        )?;

        // 3. Explorer Context Menu for images
        let ctx_base = "Software\\Classes\\SystemFileAssociations\\image\\shell\\OpenWithTiyaPhotos";
        set_hkcu_sz(ctx_base, None, "Open with Tiya Photos")?;
        set_hkcu_sz(ctx_base, Some("Icon"), &icon)?;
        set_hkcu_sz(&format!("{ctx_base}\\command"), None, &cmd)?;

        unsafe {
            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
        }
        Ok(())
    }

    pub fn unregister_hkcu() -> TiyaResult<()> {
        for key in [
            format!("Software\\Classes\\{PROG_ID}"),
            format!("Software\\{PUBLISHER}\\{APP_NAME}"),
            "Software\\Classes\\SystemFileAssociations\\image\\shell\\OpenWithTiyaPhotos"
                .to_string(),
        ] {
            let key_w = to_wide(&key);
            unsafe {
                let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(key_w.as_ptr()));
            }
        }
        unsafe {
            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
        }
        Ok(())
    }
}

/// Register per-user Windows file associations, Open With, Default Apps, and Explorer context menu.
pub fn register_file_associations(exe_path: &Path) -> TiyaResult<()> {
    #[cfg(windows)]
    {
        win_impl::register_hkcu(exe_path)
    }
    #[cfg(not(windows))]
    {
        let _ = exe_path;
        Ok(())
    }
}

/// Remove per-user Windows file associations and Explorer context menu entries.
pub fn unregister_file_associations() -> TiyaResult<()> {
    #[cfg(windows)]
    {
        win_impl::unregister_hkcu()
    }
    #[cfg(not(windows))]
    {
        Ok(())
    }
}
