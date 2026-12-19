//! thumbnail.rs - Thumbnail module implementing (most of) the freedesktop.org
//! thumbnail standard. Only normal size (128x128 px) thumbnails are stored.

use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use image::RgbaImage;

use crate::archive;
use crate::imageops;

/// Base thumbnail directory ("normal" size). On Linux this is the shared
/// $XDG_CACHE_HOME/thumbnails/normal so file managers reuse them.
pub fn thumb_base() -> PathBuf {
    if cfg!(target_os = "linux") || cfg!(target_os = "freebsd") {
        let cache = std::env::var("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| crate::prefs::home_dir().join(".cache"));
        cache.join("thumbnails")
    } else {
        crate::prefs::data_dir().join("thumbnails")
    }
}

pub fn default_thumbdir() -> PathBuf {
    thumb_base().join("normal")
}

/// file:// URI for a path, escaped like GLib's g_filename_to_uri().
pub fn path_to_uri(path: &Path) -> String {
    let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut s = abs.to_string_lossy().replace('\\', "/");
    if let Some(stripped) = s.strip_prefix("//?/") {
        s = stripped.to_string();
    }
    if !s.starts_with('/') {
        s = format!("/{}", s);
    }
    let mut out = String::from("file://");
    for b in s.bytes() {
        let c = b as char;
        if c.is_ascii_alphanumeric() || "!$&'()*+,;=:@/-._~".contains(c) {
            out.push(c);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

pub fn uri_to_path(uri: &str) -> PathBuf {
    let rest = uri.strip_prefix("file://").unwrap_or(uri);
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&rest[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    let mut s = String::from_utf8_lossy(&out).into_owned();
    // "/C:/x" -> "C:/x" on Windows.
    if cfg!(windows) && s.len() > 2 && s.as_bytes()[0] == b'/' && s.as_bytes()[2] == b':' {
        s.remove(0);
    }
    PathBuf::from(s)
}

pub fn thumbpath(path: &Path, dst_dir: &Path) -> PathBuf {
    let uri = path_to_uri(path);
    dst_dir.join(format!("{:x}.png", md5::compute(uri.as_bytes())))
}

fn mtime_secs(path: &Path) -> Option<i64> {
    let m = std::fs::metadata(path).ok()?.modified().ok()?;
    Some(m.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64)
}

/// Read tEXt chunks of a PNG thumbnail.
pub fn read_png_text(path: &Path) -> Option<Vec<(String, String)>> {
    let f = File::open(path).ok()?;
    let dec = png::Decoder::new(std::io::BufReader::new(f));
    let reader = dec.read_info().ok()?;
    let info = reader.info();
    let mut out: Vec<(String, String)> = info
        .uncompressed_latin1_text
        .iter()
        .map(|t| (t.keyword.clone(), t.text.clone()))
        .collect();
    for t in &info.utf8_text {
        if let Ok(v) = t.get_text() {
            out.push((t.keyword.clone(), v));
        }
    }
    Some(out)
}

/// Return a thumbnail for the file at <path> (image or archive). Stored
/// thumbnails are reused if they are up to date; if <create> is true new
/// thumbnails are stored. For archives without a stored thumbnail None is
/// returned when <create> is false (too costly to redo every time).
pub fn get_thumbnail(path: &Path, create: bool, dst_dir: &Path) -> Option<RgbaImage> {
    let tp = thumbpath(path, dst_dir);
    if tp.exists() {
        let text = read_png_text(&tp).unwrap_or_default();
        let mtime = text
            .iter()
            .find(|(k, _)| k == "Thumb::MTime")
            .and_then(|(_, v)| v.parse::<i64>().ok())
            .unwrap_or(-1);
        if mtime_secs(path) == Some(mtime) {
            if let Ok(img) = image::open(&tp) {
                return Some(img.to_rgba8());
            }
        }
    }
    get_new_thumbnail(path, create, dst_dir)
}

pub fn delete_thumbnail(path: &Path, dst_dir: &Path) {
    let _ = std::fs::remove_file(thumbpath(path, dst_dir));
}

fn get_new_thumbnail(path: &Path, create: bool, dst_dir: &Path) -> Option<RgbaImage> {
    if let Some(t) = archive::archive_mime_type(path) {
        if !create {
            return None;
        }
        let files = archive::list_files(path, t).ok()?;
        let cover = guess_cover(&files)?;
        let data = archive::read_single(path, t, &cover)?;
        return create_thumbnail(path, dst_dir, &data, create);
    }
    let data = std::fs::read(path).ok()?;
    create_thumbnail(path, dst_dir, &data, create)
}

fn create_thumbnail(path: &Path, dst_dir: &Path, data: &[u8], store: bool) -> Option<RgbaImage> {
    let d = imageops::decode(data)?;
    let (w, h) = d.img.dimensions();
    let thumb = imageops::make_thumbnail(&d, 128, 128, 0);
    if !store || (w <= 128 && h <= 128) {
        return Some(thumb);
    }
    let mime = match image::guess_format(data) {
        Ok(f) => f.to_mime_type().to_string(),
        Err(_) => "application/octet-stream".into(),
    };
    let tp = thumbpath(path, dst_dir);
    let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let mtime = mtime_secs(path).unwrap_or(0);
    let text = [
        ("Thumb::URI", path_to_uri(path)),
        ("Thumb::MTime", mtime.to_string()),
        ("Thumb::Size", size.to_string()),
        ("Thumb::Mimetype", mime),
        ("Thumb::Image::Width", w.to_string()),
        ("Thumb::Image::Height", h.to_string()),
        ("Software", format!("Comix {}", env!("CARGO_PKG_VERSION"))),
    ];
    let _ = write_png_with_text(&thumb, &tp, &text);
    Some(thumb)
}

fn write_png_with_text(img: &RgbaImage, dst: &Path, text: &[(&str, String)]) -> Result<(), String> {
    if let Some(d) = dst.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let tmp = dst.with_extension("png-comixtemp");
    {
        let f = File::create(&tmp).map_err(|e| e.to_string())?;
        let mut enc = png::Encoder::new(BufWriter::new(f), img.width(), img.height());
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        for (k, v) in text {
            if v.is_ascii() {
                enc.add_text_chunk(k.to_string(), v.clone()).map_err(|e| e.to_string())?;
            } else {
                enc.add_itxt_chunk(k.to_string(), v.clone()).map_err(|e| e.to_string())?;
            }
        }
        let mut w = enc.write_header().map_err(|e| e.to_string())?;
        w.write_image_data(img.as_raw()).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&tmp, dst).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dst, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// The filename within <files> most likely to be the cover.
pub fn guess_cover(files: &[String]) -> Option<String> {
    let mut files: Vec<String> = files.to_vec();
    archive::alphanumeric_sort(&mut files);
    let images: Vec<&String> = files.iter().filter(|f| archive::is_image_name(f)).collect();
    let candidate = images.iter().find(|f| {
        let l = f.to_lowercase();
        (l.contains("cover") || l.contains("front")) && !l.contains("back")
    });
    candidate.or(images.first()).map(|s| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uri_roundtrip() {
        let p = std::env::temp_dir().join("a b ñ.png");
        let u = path_to_uri(&p);
        assert!(u.starts_with("file:///"));
        assert!(u.contains("a%20b%20%C3%B1.png"));
        assert_eq!(uri_to_path(&u), std::path::absolute(&p).unwrap());
    }
    #[test]
    fn cover() {
        let f: Vec<String> = ["01.jpg", "back_cover.jpg", "Cover.jpg", "x.txt"].iter().map(|s| s.to_string()).collect();
        assert_eq!(guess_cover(&f).as_deref(), Some("Cover.jpg"));
    }
}

// --------------------------------------------------------------------------
// Thumbnail maintenance (thumbremover.py)
// --------------------------------------------------------------------------

#[derive(Default, Clone)]
pub struct CleanProgress {
    pub done: usize,
    pub total: usize,
    pub removed: usize,
    pub bytes: u64,
    pub last: String,
    pub finished: bool,
    pub cancel: bool,
}

fn stored_files(base: &Path) -> Vec<PathBuf> {
    ["normal", "large"]
        .iter()
        .filter_map(|d| std::fs::read_dir(base.join(d)).ok())
        .flat_map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()))
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e == "png"))
        .collect()
}

/// (number of thumbnails, total bytes).
pub fn count(base: &Path) -> (usize, u64) {
    let f = stored_files(base);
    let size = f.iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum();
    (f.len(), size)
}

/// Remove orphaned and outdated thumbnails. Thumbnails of non-local files
/// (network mounts of other programs) are left alone.
pub fn cleanup(base: &Path, prog: &std::sync::Mutex<CleanProgress>) {
    let files = stored_files(base);
    prog.lock().unwrap().total = files.len();
    for f in files {
        if prog.lock().unwrap().cancel {
            break;
        }
        let text = read_png_text(&f).unwrap_or_default();
        let get = |k: &str| text.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        let uri = get("Thumb::URI");
        let remote = uri.as_deref().is_some_and(|u| !u.starts_with("file://"));
        let orig = uri.as_deref().map(uri_to_path);
        let fresh = match (&orig, get("Thumb::MTime").and_then(|v| v.parse::<i64>().ok())) {
            (Some(o), Some(t)) => mtime_secs(o) == Some(t),
            _ => false,
        };
        let size = std::fs::metadata(&f).map(|m| m.len()).unwrap_or(0);
        let removed = !remote && !fresh && std::fs::remove_file(&f).is_ok();
        let mut g = prog.lock().unwrap();
        g.done += 1;
        if removed {
            g.removed += 1;
            g.bytes += size;
            g.last = orig.map(|o| o.display().to_string()).unwrap_or_default();
        }
    }
    prog.lock().unwrap().finished = true;
}
