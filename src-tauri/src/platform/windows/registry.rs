//! Minimal registry helpers (string and DWORD values, values as stored, subkey names).

use windows::core::{HSTRING, PWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteKeyValueW, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, RegSetKeyValueW, HKEY, KEY_READ,
    REG_DWORD, REG_SZ, REG_VALUE_TYPE, RRF_NOEXPAND, RRF_RT_ANY, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
};

/// A value as the registry stores it: its type (`REG_DWORD`, `REG_SZ`…) and its bytes.
pub struct Stored {
    pub kind: u32,
    pub data: Vec<u8>,
}

/// The value as stored, whatever its type, or `None` when there is no such value.
pub fn read_stored(root: HKEY, key: &str, value: &str) -> Option<Stored> {
    let (key, value) = (HSTRING::from(key), HSTRING::from(value));
    let flags = RRF_RT_ANY | RRF_NOEXPAND;
    let mut kind = REG_VALUE_TYPE(0);
    let mut size: u32 = 0;
    if unsafe { RegGetValueW(root, &key, &value, flags, Some(&mut kind), None, Some(&mut size)) } != ERROR_SUCCESS {
        return None;
    }
    let mut data = vec![0u8; size as usize];
    let status =
        unsafe { RegGetValueW(root, &key, &value, flags, Some(&mut kind), Some(data.as_mut_ptr().cast()), Some(&mut size)) };
    if status != ERROR_SUCCESS {
        return None;
    }
    data.truncate(size as usize);
    Some(Stored { kind: kind.0, data })
}

/// Writes a value back exactly as [`read_stored`] found it.
pub fn write_stored(root: HKEY, key: &str, value: &str, stored: &Stored) -> Result<(), String> {
    let status = unsafe {
        RegSetKeyValueW(
            root,
            &HSTRING::from(key),
            &HSTRING::from(value),
            stored.kind,
            Some(stored.data.as_ptr().cast()),
            stored.data.len() as u32,
        )
    };
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!("registry write failed ({})", status.0))
    }
}

/// Names of `key`'s subkeys (none if the key does not exist).
pub fn subkeys(root: HKEY, key: &str) -> Vec<String> {
    let mut handle = HKEY::default();
    if unsafe { RegOpenKeyExW(root, &HSTRING::from(key), None, KEY_READ, &mut handle) } != ERROR_SUCCESS {
        return Vec::new();
    }
    let mut names = Vec::new();
    // key names are at most 255 characters
    let mut buf = [0u16; 256];
    for index in 0.. {
        let mut len = buf.len() as u32;
        let status = unsafe { RegEnumKeyExW(handle, index, Some(PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None) };
        if status != ERROR_SUCCESS {
            break;
        }
        names.push(String::from_utf16_lossy(&buf[..len as usize]));
    }
    unsafe {
        let _ = RegCloseKey(handle);
    }
    names
}

pub fn read_string(root: HKEY, key: &str, value: &str) -> Option<String> {
    let (key, value) = (HSTRING::from(key), HSTRING::from(value));
    let mut size: u32 = 0;
    let status = unsafe { RegGetValueW(root, &key, &value, RRF_RT_REG_SZ, None, None, Some(&mut size)) };
    if status != ERROR_SUCCESS || size == 0 {
        return None;
    }
    let mut buf = vec![0u16; (size as usize).div_ceil(2)];
    let status = unsafe {
        RegGetValueW(root, &key, &value, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut size))
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..len]))
}

pub fn read_dword(root: HKEY, key: &str, value: &str) -> Option<u32> {
    let (key, value) = (HSTRING::from(key), HSTRING::from(value));
    let mut data: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(root, &key, &value, RRF_RT_REG_DWORD, None, Some((&mut data as *mut u32).cast()), Some(&mut size))
    };
    (status == ERROR_SUCCESS).then_some(data)
}

pub fn write_string(root: HKEY, key: &str, value: &str, data: &str) -> Result<(), String> {
    let wide: Vec<u16> = data.encode_utf16().chain(std::iter::once(0)).collect();
    let status = unsafe {
        RegSetKeyValueW(
            root,
            &HSTRING::from(key),
            &HSTRING::from(value),
            REG_SZ.0,
            Some(wide.as_ptr().cast()),
            (wide.len() * 2) as u32,
        )
    };
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!("registry write failed ({})", status.0))
    }
}

pub fn write_dword(root: HKEY, key: &str, value: &str, data: u32) -> Result<(), String> {
    let status = unsafe {
        RegSetKeyValueW(
            root,
            &HSTRING::from(key),
            &HSTRING::from(value),
            REG_DWORD.0,
            Some((&data as *const u32).cast()),
            std::mem::size_of::<u32>() as u32,
        )
    };
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!("registry write failed ({})", status.0))
    }
}

pub fn delete_value(root: HKEY, key: &str, value: &str) -> Result<(), String> {
    let status = unsafe { RegDeleteKeyValueW(root, &HSTRING::from(key), &HSTRING::from(value)) };
    match status.0 {
        0 | 2 => Ok(()), // ERROR_SUCCESS, ERROR_FILE_NOT_FOUND
        code => Err(format!("registry delete failed ({code})")),
    }
}
