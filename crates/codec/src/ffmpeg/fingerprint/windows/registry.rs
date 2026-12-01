use std::fmt::Write as _;

use ::windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS};
use ::windows::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY, REG_DWORD, REG_EXPAND_SZ, REG_MULTI_SZ,
    REG_SZ, REG_VALUE_TYPE, RegCloseKey, RegEnumKeyExW, RegEnumValueW, RegOpenKeyExW,
    RegQueryValueExW,
};
use ::windows::core::{PCWSTR, PWSTR};

use super::super::text::{reg_multi_sz, utf16_units, utf16_until_nul};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(super) struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

impl Key {
    pub(super) fn open(path: &str) -> Result<Self, String> {
        let wide = wide(path);
        let mut key = HKEY::default();
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(wide.as_ptr()),
                None,
                KEY_READ | KEY_WOW64_64KEY,
                &mut key,
            )
        };
        status.ok().map_err(|err| format!("{path}: {err}"))?;
        Ok(Self(key))
    }

    pub(super) fn subkeys(&self) -> Vec<String> {
        let mut names = Vec::new();
        let mut buffer = [0u16; 256];
        for index in 0.. {
            let mut len = buffer.len() as u32;
            let status = unsafe {
                RegEnumKeyExW(
                    self.0,
                    index,
                    Some(PWSTR(buffer.as_mut_ptr())),
                    &mut len,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if status == ERROR_NO_MORE_ITEMS || status.is_err() {
                break;
            }
            names.push(String::from_utf16_lossy(&buffer[..len as usize]));
        }
        names
    }

    pub(super) fn value_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        let mut buffer = vec![0u16; 16_384];
        for index in 0.. {
            let mut len = buffer.len() as u32;
            let status = unsafe {
                RegEnumValueW(
                    self.0,
                    index,
                    Some(PWSTR(buffer.as_mut_ptr())),
                    &mut len,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if status == ERROR_NO_MORE_ITEMS || status.is_err() {
                break;
            }
            names.push(String::from_utf16_lossy(&buffer[..len as usize]));
        }
        names
    }

    fn value(&self, name: &str) -> Result<Option<(REG_VALUE_TYPE, Vec<u8>)>, String> {
        let wide = wide(name);
        let mut kind = REG_VALUE_TYPE::default();
        let mut size = 0u32;
        let status = unsafe {
            RegQueryValueExW(
                self.0,
                PCWSTR(wide.as_ptr()),
                None,
                Some(&raw mut kind),
                None,
                Some(&raw mut size),
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        status.ok().map_err(|err| format!("{name}: {err}"))?;
        let mut data = vec![0u8; size as usize];
        let status = unsafe {
            RegQueryValueExW(
                self.0,
                PCWSTR(wide.as_ptr()),
                None,
                Some(&raw mut kind),
                Some(data.as_mut_ptr()),
                Some(&raw mut size),
            )
        };
        if status == ERROR_MORE_DATA {
            return Err(format!("{name}: the value changed while being read"));
        }
        status.ok().map_err(|err| format!("{name}: {err}"))?;
        data.truncate(size as usize);
        Ok(Some((kind, data)))
    }

    pub(super) fn value_text(&self, name: &str) -> String {
        match self.value(name) {
            Ok(None) => "-".to_owned(),
            Ok(Some((kind, data))) if kind == REG_SZ || kind == REG_EXPAND_SZ => utf16_bytes(&data),
            Ok(Some((kind, data))) if kind == REG_MULTI_SZ => reg_multi_sz(&data).join(";"),
            Ok(Some((kind, data))) if kind == REG_DWORD && data.len() == 4 => {
                u32::from_le_bytes([data[0], data[1], data[2], data[3]]).to_string()
            }
            Ok(Some((kind, data))) => {
                let mut text = format!("{}:", kind.0);
                for byte in data {
                    let _ = write!(text, "{byte:02x}");
                }
                text
            }
            Err(err) => format!("error {err}"),
        }
    }

    pub(super) fn value_strings(&self, name: &str) -> Vec<String> {
        match self.value(name) {
            Ok(Some((kind, data))) if kind == REG_MULTI_SZ => reg_multi_sz(&data),
            Ok(Some((kind, data))) if kind == REG_SZ || kind == REG_EXPAND_SZ => {
                let text = utf16_bytes(&data);
                if text.is_empty() {
                    Vec::new()
                } else {
                    vec![text]
                }
            }
            _ => Vec::new(),
        }
    }
}

fn utf16_bytes(bytes: &[u8]) -> String {
    utf16_until_nul(&utf16_units(bytes))
}
