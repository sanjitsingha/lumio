//! Keeps secrets in Windows Credential Manager, never in a file of Lummo's own.

use windows::core::{HSTRING, PWSTR};
use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows::Win32::Security::Credentials::{
    CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC,
};

fn target(name: &str) -> HSTRING {
    HSTRING::from(format!("com.lumio.desktop/{name}"))
}

pub fn set(name: &str, label: &str, secret: &str) -> Result<(), String> {
    let (target, label) = (target(name), HSTRING::from(label));
    let mut blob = secret.as_bytes().to_vec();
    let credential = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        // neither string is written to: the fields only lack a const type
        TargetName: PWSTR(target.as_ptr().cast_mut()),
        UserName: PWSTR(label.as_ptr().cast_mut()),
        CredentialBlobSize: u32::try_from(blob.len()).map_err(|e| e.to_string())?,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    unsafe { CredWriteW(&credential, 0) }.map_err(|e| e.to_string())
}

pub fn get(name: &str) -> Result<Option<String>, String> {
    let mut credential: *mut CREDENTIALW = std::ptr::null_mut();
    match unsafe { CredReadW(&target(name), CRED_TYPE_GENERIC, None, &mut credential) } {
        Err(e) if e.code() == ERROR_NOT_FOUND.to_hresult() => return Ok(None),
        Err(e) => return Err(e.to_string()),
        Ok(()) => {}
    }
    let bytes = unsafe {
        let found = &*credential;
        let bytes = if found.CredentialBlob.is_null() {
            Vec::new()
        } else {
            std::slice::from_raw_parts(found.CredentialBlob, found.CredentialBlobSize as usize).to_vec()
        };
        CredFree(credential.cast());
        bytes
    };
    String::from_utf8(bytes).map(Some).map_err(|e| e.to_string())
}

pub fn delete(name: &str) -> Result<(), String> {
    match unsafe { CredDeleteW(&target(name), CRED_TYPE_GENERIC, None) } {
        Err(e) if e.code() != ERROR_NOT_FOUND.to_hresult() => Err(e.to_string()),
        _ => Ok(()),
    }
}
