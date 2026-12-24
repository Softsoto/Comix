//! secrets.rs - Passwords of encrypted archives that the user asked Comix to
//! remember (MComix #110).
//!
//! On Windows they are encrypted with DPAPI (only the same Windows user can
//! read them back); on Linux the file can be read only by its owner (0600),
//! like the keyrings of other programs that keep it in a file.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn store_path() -> PathBuf {
    crate::prefs::data_dir().join("passwords.json")
}

fn key(path: &Path) -> String {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()).to_string_lossy().into_owned()
}

fn load() -> BTreeMap<String, String> {
    load_from(&store_path())
}

fn load_from(p: &Path) -> BTreeMap<String, String> {
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn save(m: &BTreeMap<String, String>) {
    save_to(&store_path(), m)
}

fn save_to(p: &Path, m: &BTreeMap<String, String>) {
    let p = p.to_path_buf();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if m.is_empty() {
        let _ = std::fs::remove_file(&p);
        return;
    }
    let Ok(s) = serde_json::to_string_pretty(m) else { return };
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        if let Ok(mut f) = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&p) {
            let _ = f.write_all(s.as_bytes());
        }
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    let _ = std::fs::write(&p, s);
}

/// Remember the password of the archive at <path>.
pub fn remember(path: &Path, pw: &str) {
    let mut m = load();
    m.insert(key(path), hex(&protect(pw.as_bytes())));
    save(&m);
}

/// The remembered password of <path>, if any.
pub fn recall(path: &Path) -> Option<String> {
    let m = load();
    let v = unhex(m.get(&key(path))?)?;
    String::from_utf8(unprotect(&v)?).ok()
}

pub fn forget(path: &Path) {
    let mut m = load();
    if m.remove(&key(path)).is_some() {
        save(&m);
    }
}

pub fn count() -> usize {
    load().len()
}

pub fn forget_all() {
    save(&BTreeMap::new());
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

#[cfg(windows)]
mod dpapi {
    #[repr(C)]
    pub struct Blob {
        pub len: u32,
        pub data: *mut u8,
    }
    #[link(name = "crypt32")]
    unsafe extern "system" {
        pub fn CryptProtectData(input: *const Blob, descr: *const u16, entropy: *const Blob, reserved: *mut core::ffi::c_void, prompt: *mut core::ffi::c_void, flags: u32, out: *mut Blob) -> i32;
        pub fn CryptUnprotectData(input: *const Blob, descr: *mut *mut u16, entropy: *const Blob, reserved: *mut core::ffi::c_void, prompt: *mut core::ffi::c_void, flags: u32, out: *mut Blob) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn LocalFree(p: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
    }
    /// CRYPTPROTECT_UI_FORBIDDEN
    pub const NO_UI: u32 = 1;

    pub fn run(data: &[u8], encrypt: bool) -> Option<Vec<u8>> {
        let input = Blob { len: data.len() as u32, data: data.as_ptr() as *mut u8 };
        let mut out = Blob { len: 0, data: std::ptr::null_mut() };
        let null = std::ptr::null_mut();
        // SAFETY: plain Win32 calls with valid blobs; the output buffer is
        // copied and then freed with LocalFree as documented.
        unsafe {
            let ok = if encrypt {
                CryptProtectData(&input, std::ptr::null(), std::ptr::null(), null, null, NO_UI, &mut out)
            } else {
                CryptUnprotectData(&input, std::ptr::null_mut(), std::ptr::null(), null, null, NO_UI, &mut out)
            };
            if ok == 0 || out.data.is_null() {
                return None;
            }
            let v = std::slice::from_raw_parts(out.data, out.len as usize).to_vec();
            LocalFree(out.data as *mut _);
            Some(v)
        }
    }
}

#[cfg(windows)]
fn protect(b: &[u8]) -> Vec<u8> {
    let mut v = vec![b'D'];
    v.extend(dpapi::run(b, true).unwrap_or_default());
    v
}

#[cfg(windows)]
fn unprotect(b: &[u8]) -> Option<Vec<u8>> {
    match b.split_first()? {
        (b'D', rest) => dpapi::run(rest, false),
        _ => None,
    }
}

#[cfg(not(windows))]
fn protect(b: &[u8]) -> Vec<u8> {
    let mut v = vec![b'P'];
    v.extend_from_slice(b);
    v
}

#[cfg(not(windows))]
fn unprotect(b: &[u8]) -> Option<Vec<u8>> {
    match b.split_first()? {
        (b'P', rest) => Some(rest.to_vec()),
        _ => None,
    }
}

#[cfg(test)]
mod t {
    use super::*;

    #[test]
    fn stored_encrypted_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path().join("passwords.json");
        let p = dir.path().join("libro.cbz");
        let mut m = BTreeMap::new();
        m.insert(key(&p), hex(&protect("clave ñ".as_bytes())));
        save_to(&store, &m);
        let raw = std::fs::read_to_string(&store).unwrap();
        assert!(!raw.contains("clave"), "stored in clear: {raw}");
        let back = load_from(&store);
        let v = unhex(back.get(&key(&p)).unwrap()).unwrap();
        assert_eq!(String::from_utf8(unprotect(&v).unwrap()).unwrap(), "clave ñ");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&store).unwrap().permissions().mode() & 0o777, 0o600);
        }
        save_to(&store, &BTreeMap::new());
        assert!(!store.exists());
    }
}