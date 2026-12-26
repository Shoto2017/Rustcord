#[cfg(windows)]
mod win {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
    };

    const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const VALUE_NAME: &str = "Rustcord";

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    pub(super) fn extract_exe_from_command(cmd: &str) -> &str {
        let trimmed = cmd.trim();
        if let Some(rest) = trimmed.strip_prefix('"') {
            if let Some((quoted, _)) = rest.split_once('"') {
                return quoted.trim();
            }
        }
        trimmed.split_whitespace().next().unwrap_or("")
    }

    pub fn is_enabled() -> bool {
        let subkey = to_wide(RUN_KEY);
        let value = to_wide(VALUE_NAME);
        let mut hkey: HKEY = std::ptr::null_mut();
        unsafe {
            if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_QUERY_VALUE, &mut hkey)
                != ERROR_SUCCESS
            {
                return false;
            }
            let mut value_type: u32 = 0;
            let mut byte_len: u32 = 0;
            let status = RegQueryValueExW(
                hkey,
                value.as_ptr(),
                std::ptr::null_mut(),
                &mut value_type,
                std::ptr::null_mut(),
                &mut byte_len,
            );
            if status != ERROR_SUCCESS || value_type != REG_SZ || byte_len == 0 {
                RegCloseKey(hkey);
                return false;
            }

            let mut buf = vec![0u16; (byte_len as usize).div_ceil(2)];
            let status2 = RegQueryValueExW(
                hkey,
                value.as_ptr(),
                std::ptr::null_mut(),
                &mut value_type,
                buf.as_mut_ptr() as *mut u8,
                &mut byte_len,
            );
            RegCloseKey(hkey);
            if status2 != ERROR_SUCCESS {
                return false;
            }

            let nul_pos = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            let raw = String::from_utf16_lossy(&buf[..nul_pos]);
            let reg_exe = extract_exe_from_command(&raw);
            if reg_exe.is_empty() {
                return false;
            }
            match std::env::current_exe() {
                Ok(cur) => cur.to_string_lossy().eq_ignore_ascii_case(reg_exe),
                Err(_) => true,
            }
        }
    }

    pub fn set_enabled(enable: bool, start_minimized: bool) -> Result<(), String> {
        let subkey = to_wide(RUN_KEY);
        let value = to_wide(VALUE_NAME);
        let mut hkey: HKEY = std::ptr::null_mut();

        unsafe {
            let open_status =
                RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_SET_VALUE, &mut hkey);
            if open_status != ERROR_SUCCESS {
                return Err(format!("Failed to open HKCU Run key (code {open_status})"));
            }

            let res = if enable {
                let exe = std::env::current_exe()
                    .map_err(|e| format!("Failed to resolve exe path: {e}"))?;
                let cmd = if start_minimized {
                    format!("\"{}\" --minimized", exe.display())
                } else {
                    format!("\"{}\"", exe.display())
                };
                let wide_cmd = to_wide(&cmd);
                let byte_len = (wide_cmd.len() * std::mem::size_of::<u16>()) as u32;
                let status = RegSetValueExW(
                    hkey,
                    value.as_ptr(),
                    0,
                    REG_SZ,
                    wide_cmd.as_ptr() as *const u8,
                    byte_len,
                );
                if status == ERROR_SUCCESS {
                    Ok(())
                } else {
                    Err(format!("Failed to set Run value (code {status})"))
                }
            } else {
                let status = RegDeleteValueW(hkey, value.as_ptr());
                if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
                    Ok(())
                } else {
                    Err(format!("Failed to remove Run value (code {status})"))
                }
            };

            RegCloseKey(hkey);
            res
        }
    }
}

#[cfg(windows)]
pub use win::{is_enabled, set_enabled};

#[cfg(not(windows))]
pub fn is_enabled() -> bool {
    false
}

#[cfg(not(windows))]
pub fn set_enabled(_enable: bool, _start_minimized: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(all(test, windows))]
mod tests {
    use super::win::extract_exe_from_command;

    #[test]
    fn test_extract_exe_from_command() {
        assert_eq!(
            extract_exe_from_command(r#""C:\Program Files\Rustcord\rustcord.exe" --minimized"#),
            r"C:\Program Files\Rustcord\rustcord.exe"
        );
        assert_eq!(
            extract_exe_from_command(r#""F:\Rustcord\rustcord.exe""#),
            r"F:\Rustcord\rustcord.exe"
        );
        assert_eq!(
            extract_exe_from_command(r"F:\Rustcord\rustcord.exe --minimized"),
            r"F:\Rustcord\rustcord.exe"
        );
    }
}
