//! openwith.rs - "Open with": run the user's own programs on the current
//! page (keys 1-9). Copyright (C) 2026 Sebastian Sotomontes, GPL v2+.
//!
//! A command line is split like a shell does (quotes group words) and the
//! placeholders are replaced in each word:
//!   %f  the image file (pages inside archives are written to a temporary file)
//!   %a  the archive (empty for plain images)
//!   %d  the directory of the archive or image
//!   %%  a percent sign

use std::path::Path;
use std::process::{Command, Stdio};

/// Split <cmd> into words: spaces separate words, "double" and 'single'
/// quotes group them. Backslashes are kept as they are (Windows paths).
pub fn split(cmd: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut in_word = false;
    for c in cmd.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => cur.push(c),
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                in_word = true;
            }
            None if c.is_whitespace() => {
                if in_word {
                    out.push(std::mem::take(&mut cur));
                    in_word = false;
                }
            }
            None => {
                cur.push(c);
                in_word = true;
            }
        }
    }
    if in_word {
        out.push(cur);
    }
    out
}

/// Replace the placeholders of one word.
pub fn expand(word: &str, image: Option<&Path>, archive: Option<&Path>, dir: Option<&Path>) -> String {
    let s = |p: Option<&Path>| p.map(|p| p.display().to_string()).unwrap_or_default();
    let mut out = String::new();
    let mut it = word.chars().peekable();
    while let Some(c) = it.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match it.peek() {
            Some('f') => out.push_str(&s(image)),
            Some('a') => out.push_str(&s(archive)),
            Some('d') => out.push_str(&s(dir)),
            Some('%') => out.push('%'),
            _ => {
                out.push('%');
                continue;
            }
        }
        it.next();
    }
    out
}

/// The program and arguments that <cmd> runs. Without any placeholder the
/// image is added at the end, like "Open with" in a file manager.
pub fn build(cmd: &str, image: Option<&Path>, archive: Option<&Path>, dir: Option<&Path>) -> Option<Vec<String>> {
    let words = split(cmd);
    if words.is_empty() {
        return None;
    }
    let has_placeholder = words.iter().any(|w| w.contains("%f") || w.contains("%a") || w.contains("%d"));
    let mut v: Vec<String> = words.iter().map(|w| expand(w, image, archive, dir)).collect();
    if !has_placeholder {
        if let Some(i) = image {
            v.push(i.display().to_string());
        }
    }
    Some(v)
}

/// Start the command without waiting for it.
pub fn run(cmd: &str, image: Option<&Path>, archive: Option<&Path>, dir: Option<&Path>) -> Result<(), String> {
    let v = build(cmd, image, archive, dir).ok_or_else(|| crate::i18n::tr("The command is empty."))?;
    let mut c = Command::new(&v[0]);
    c.args(&v[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if let Some(d) = dir {
        c.current_dir(d);
    }
    c.spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_and_expand() {
        assert_eq!(split(r#"gimp  "C:\My Files\x.png"  -n"#), vec!["gimp", r"C:\My Files\x.png", "-n"]);
        assert_eq!(split("a '' b"), vec!["a", "", "b"]);
        let img = Path::new("/tmp/p 1.jpg");
        let arc = Path::new("/c/book.cbz");
        let v = build("viewer --file=%f --from %a %d 100%%", Some(img), Some(arc), Some(Path::new("/c"))).unwrap();
        assert_eq!(v, vec!["viewer", "--file=/tmp/p 1.jpg", "--from", "/c/book.cbz", "/c", "100%"]);
        // No placeholder: the image goes at the end.
        assert_eq!(build("mspaint", Some(img), None, None).unwrap(), vec!["mspaint", "/tmp/p 1.jpg"]);
        assert!(build("   ", Some(img), None, None).is_none());
    }
}

/// Print the image at <path>: on Windows through the "print" verb of the
/// shell (the print dialog of the program that handles images); elsewhere
/// with lp (CUPS), falling back to lpr.
pub fn print_file(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "shell32")]
        unsafe extern "system" {
            fn ShellExecuteW(hwnd: isize, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
        }
        let w = |s: &std::ffi::OsStr| s.encode_wide().chain(Some(0)).collect::<Vec<u16>>();
        let verb = w(std::ffi::OsStr::new("print"));
        let file = w(path.as_os_str());
        // SAFETY: null-terminated UTF-16 strings that live through the call.
        let r = unsafe { ShellExecuteW(0, verb.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), 1) };
        if r > 32 { Ok(()) } else { Err(format!("error {r}")) }
    }
    #[cfg(not(windows))]
    {
        for exe in ["lp", "lpr"] {
            if let Ok(out) = Command::new(exe).arg(path).stdin(Stdio::null()).output() {
                if out.status.success() {
                    return Ok(());
                }
                return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
            }
        }
        Err("lp / lpr".into())
    }
}
