//! archive.rs - Archive handling (extract/create).
//!
//! Like the original Extractor, files are extracted in a background thread in
//! a chosen priority order and other threads can wait for a specific file.
//! The revival keeps the extracted data in memory instead of a temp dir and
//! also reads 7z (.cb7). RAR archives are unpacked to a temporary directory by
//! an external program, as in the original (see rar_dir).

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufReader, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use crate::i18n::tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArchiveType {
    Zip,
    Rar,
    Tar,
    Gzip,
    Bzip2,
    SevenZip,
}

impl ArchiveType {
    pub fn to_int(self) -> i64 {
        // Same numbering as Comix 4 (ZIP, RAR, TAR, GZIP, BZIP2) + 7z.
        match self {
            ArchiveType::Zip => 0,
            ArchiveType::Rar => 1,
            ArchiveType::Tar => 2,
            ArchiveType::Gzip => 3,
            ArchiveType::Bzip2 => 4,
            ArchiveType::SevenZip => 5,
        }
    }
    pub fn from_int(i: i64) -> Option<Self> {
        Some(match i {
            0 => ArchiveType::Zip,
            1 => ArchiveType::Rar,
            2 => ArchiveType::Tar,
            3 => ArchiveType::Gzip,
            4 => ArchiveType::Bzip2,
            5 => ArchiveType::SevenZip,
            _ => return None,
        })
    }
}

/// Return a text representation of an archive type.
pub fn get_name(t: ArchiveType) -> String {
    match t {
        ArchiveType::Zip => tr("ZIP archive"),
        ArchiveType::Tar => tr("Tar archive"),
        ArchiveType::Gzip => tr("Gzip compressed tar archive"),
        ArchiveType::Bzip2 => tr("Bzip2 compressed tar archive"),
        ArchiveType::Rar => tr("RAR archive"),
        ArchiveType::SevenZip => tr("7z archive"),
    }
}

const IMAGE_EXTS: &[&str] = &["jpg", "jpeg", "png", "gif", "tif", "tiff", "webp", "bmp"];

/// The original used `\.(jpg|jpeg|png|gif|tif|tiff)\s*$` (case-insensitive).
pub fn is_image_name(name: &str) -> bool {
    has_ext(name, IMAGE_EXTS)
}

pub fn has_ext<S: AsRef<str>>(name: &str, exts: &[S]) -> bool {
    let n = name.trim_end().to_lowercase();
    match n.rsplit_once('.') {
        Some((_, ext)) => exts.iter().any(|e| e.as_ref().eq_ignore_ascii_case(ext)),
        None => false,
    }
}

/// Return the archive type of <path> or None for non-archives (by magic).
pub fn archive_mime_type(path: &Path) -> Option<ArchiveType> {
    let mut f = File::open(path).ok()?;
    if !f.metadata().ok()?.is_file() {
        return None;
    }
    let mut head = [0u8; 512];
    let n = f.read(&mut head).ok()?;
    let head = &head[..n];
    if head.starts_with(b"PK\x03\x04") || head.starts_with(b"PK\x05\x06") || head.starts_with(b"PK\x07\x08") {
        return Some(ArchiveType::Zip);
    }
    if head.starts_with(b"Rar!") {
        return Some(ArchiveType::Rar);
    }
    if head.starts_with(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]) {
        return Some(ArchiveType::SevenZip);
    }
    if head.starts_with(b"BZh") {
        return is_compressed_tar(path, true).then_some(ArchiveType::Bzip2);
    }
    if head.starts_with(&[0x1f, 0x8b]) {
        return is_compressed_tar(path, false).then_some(ArchiveType::Gzip);
    }
    if n >= 262 && &head[257..262] == b"ustar" {
        return Some(ArchiveType::Tar);
    }
    // Old-style (v7) tar: validate the header checksum.
    if n >= 512 && tar_checksum_ok(head) {
        return Some(ArchiveType::Tar);
    }
    // Self-extracting / prefixed zip: zip crate can find the central dir.
    if zip::ZipArchive::new(BufReader::new(File::open(path).ok()?)).is_ok() {
        return Some(ArchiveType::Zip);
    }
    None
}

fn tar_checksum_ok(h: &[u8]) -> bool {
    let field = &h[148..156];
    let s: String = field.iter().take_while(|&&b| b != 0 && b != b' ').map(|&b| b as char).collect();
    let Ok(expected) = u32::from_str_radix(s.trim(), 8) else { return false };
    let mut sum: u32 = 0;
    for (i, &b) in h[..512].iter().enumerate() {
        sum += if (148..156).contains(&i) { b' ' as u32 } else { b as u32 };
    }
    sum == expected && expected != 0
}

fn is_compressed_tar(path: &Path, bz: bool) -> bool {
    let Ok(f) = File::open(path) else { return false };
    let mut buf = [0u8; 512];
    let mut r: Box<dyn Read> = if bz {
        Box::new(bzip2::read::BzDecoder::new(BufReader::new(f)))
    } else {
        Box::new(flate2::read::GzDecoder::new(BufReader::new(f)))
    };
    if r.read_exact(&mut buf).is_err() {
        return false;
    }
    &buf[257..262] == b"ustar" || tar_checksum_ok(&buf)
}

fn open_tar(path: &Path, t: ArchiveType) -> std::io::Result<tar::Archive<Box<dyn Read + Send>>> {
    let f = BufReader::new(File::open(path)?);
    let r: Box<dyn Read + Send> = match t {
        ArchiveType::Gzip => Box::new(flate2::read::GzDecoder::new(f)),
        ArchiveType::Bzip2 => Box::new(bzip2::read::BzDecoder::new(f)),
        _ => Box::new(f),
    };
    Ok(tar::Archive::new(r))
}

/// A RAR archive unpacked to a temporary directory (removed on drop).
struct RarDir {
    key: (PathBuf, Option<std::time::SystemTime>, u64),
    dir: PathBuf,
    files: HashMap<String, PathBuf>,
}

impl Drop for RarDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The last unpacked RAR, so listing and reading it unpacks only once.
static LAST_RAR: Mutex<Option<Arc<RarDir>>> = Mutex::new(None);

/// Forget the last RAR archive and remove its temporary files.
pub fn cleanup() {
    *LAST_RAR.lock().unwrap() = None;
}

/// Programs able to unpack RAR, in order of preference. The archive is fed
/// to tar through stdin and unpacked in the current directory, so that no
/// path needs to survive its command line encoding.
fn rar_commands(path: &Path) -> Vec<Command> {
    let mut v = Vec::new();
    let mut tar = |exe: PathBuf| {
        if let Ok(f) = File::open(path) {
            let mut c = Command::new(exe);
            c.args(["-x", "-f", "-"]).stdin(f);
            v.push(c);
        }
    };
    if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
        tar(root.join("System32").join("tar.exe"));
    } else {
        tar("bsdtar".into());
    }
    let pf = |p: &str| ["ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(std::env::var_os).map(|d| PathBuf::from(d).join(p)).find(|p| p.is_file());
    let (mut unrar, mut seven) = (PathBuf::from("unrar"), PathBuf::from("7z"));
    if cfg!(windows) {
        unrar = pf("WinRAR\\UnRAR.exe").unwrap_or(unrar);
        seven = pf("7-Zip\\7z.exe").unwrap_or(seven);
    }
    let mut c = Command::new(unrar);
    c.args(["x", "-o+", "-p-", "-idq", "--"]).arg(path).stdin(Stdio::null());
    v.push(c);
    let mut c = Command::new(seven);
    c.args(["x", "-y", "-p-", "--"]).arg(path).stdin(Stdio::null());
    v.push(c);
    v
}

/// Unpack the RAR archive at <path>, or return it if it was the last one.
fn rar_dir(path: &Path) -> Result<Arc<RarDir>, String> {
    static N: AtomicU64 = AtomicU64::new(0);
    let path = std::path::absolute(path).map_err(|e| e.to_string())?;
    let m = std::fs::metadata(&path).map_err(|e| e.to_string())?;
    let key = (path.clone(), m.modified().ok(), m.len());
    if let Some(d) = LAST_RAR.lock().unwrap().as_ref().filter(|d| d.key == key) {
        return Ok(d.clone());
    }
    let mut started = false;
    for mut cmd in rar_commands(&path) {
        let dir = std::env::temp_dir().join(format!("comix-rar-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let mut d = RarDir { key: key.clone(), dir: dir.clone(), files: HashMap::new() };
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let Ok(status) = cmd.current_dir(&dir).stdout(Stdio::null()).stderr(Stdio::null()).status() else { continue };
        started = true;
        walk(&dir, &dir, &mut d.files);
        // A damaged archive still shows the pages that could be unpacked.
        if status.success() || !d.files.is_empty() {
            let d = Arc::new(d);
            *LAST_RAR.lock().unwrap() = Some(d.clone());
            return Ok(d);
        }
    }
    Err(if started { tr("The RAR archive could not be read.") } else { tr("No program able to read RAR archives was found (bsdtar, unrar or 7z).") })
}

/// Regular files below <dir>; links are ignored on purpose.
fn walk(root: &Path, dir: &Path, out: &mut HashMap<String, PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(t) = e.file_type() else { continue };
        let p = e.path();
        if t.is_dir() {
            walk(root, &p, out);
        } else if t.is_file() {
            if let Ok(r) = p.strip_prefix(root) {
                out.insert(r.to_string_lossy().replace('\\', "/"), p);
            }
        }
    }
}

/// Return the names of all (non-directory) files in the archive.
pub fn list_files(path: &Path, t: ArchiveType) -> Result<Vec<String>, String> {
    match t {
        ArchiveType::Zip => {
            let z = zip::ZipArchive::new(BufReader::new(File::open(path).map_err(|e| e.to_string())?))
                .map_err(|e| e.to_string())?;
            Ok(z.file_names()
                .filter_map(|n| n.ok())
                .filter(|n| !n.ends_with('/') && !n.ends_with('\\'))
                .map(|s| s.to_string())
                .collect())
        }
        ArchiveType::Tar | ArchiveType::Gzip | ArchiveType::Bzip2 => {
            let mut a = open_tar(path, t).map_err(|e| e.to_string())?;
            let mut out = Vec::new();
            for e in a.entries().map_err(|e| e.to_string())? {
                let e = e.map_err(|e| e.to_string())?;
                if e.header().entry_type().is_file() {
                    if let Ok(p) = e.path() {
                        out.push(p.to_string_lossy().replace('\\', "/"));
                    }
                }
            }
            Ok(out)
        }
        ArchiveType::Rar => {
            let d = rar_dir(path)?;
            let mut out: Vec<String> = d.files.keys().cloned().collect();
            alphanumeric_sort(&mut out);
            Ok(out)
        }
        ArchiveType::SevenZip => {
            let r = sevenz_rust2::ArchiveReader::open(path, sevenz_rust2::Password::empty())
                .map_err(|e| e.to_string())?;
            Ok(r.archive()
                .files
                .iter()
                .filter(|f| !f.is_directory())
                .map(|f| f.name().replace('\\', "/"))
                .collect())
        }
    }
}

/// Shared state between the extracting thread and its readers.
pub struct Extracted {
    files: Mutex<HashMap<String, Option<Arc<Vec<u8>>>>>,
    cond: Condvar,
    finished: AtomicBool,
    stop: AtomicBool,
}

impl Extracted {
    fn new() -> Arc<Self> {
        Arc::new(Extracted {
            files: Mutex::new(HashMap::new()),
            cond: Condvar::new(),
            finished: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        })
    }

    fn put(&self, name: &str, data: Option<Vec<u8>>) {
        let mut g = self.files.lock().unwrap();
        g.insert(name.to_string(), data.map(Arc::new));
        self.cond.notify_all();
    }

    /// Block until the file <name> has been extracted (or the extraction
    /// ended). Returns None for broken/missing files.
    pub fn wait(&self, name: &str) -> Option<Arc<Vec<u8>>> {
        let mut g = self.files.lock().unwrap();
        loop {
            if let Some(v) = g.get(name) {
                return v.clone();
            }
            if self.finished.load(Ordering::SeqCst) {
                return None;
            }
            g = self.cond.wait(g).unwrap();
        }
    }

    pub fn is_ready(&self, name: &str) -> bool {
        self.files.lock().unwrap().contains_key(name) || self.finished.load(Ordering::SeqCst)
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    fn finish(&self) {
        let _g = self.files.lock().unwrap();
        self.finished.store(true, Ordering::SeqCst);
        self.cond.notify_all();
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }
}

/// Start extracting <files> (in that priority order where the format allows
/// random access) from the archive at <path> in a new thread.
pub fn extract(path: &Path, t: ArchiveType, files: Vec<String>) -> Arc<Extracted> {
    let shared = Extracted::new();
    let s = shared.clone();
    let path = path.to_path_buf();
    std::thread::Builder::new()
        .name("comix-extract".into())
        .spawn(move || {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                extract_thread(&path, t, &files, &s);
            }));
            // Anything not extracted (corrupt archive) is marked as broken.
            s.finish();
        })
        .expect("spawn extractor");
    shared
}

fn extract_thread(path: &Path, t: ArchiveType, files: &[String], s: &Extracted) {
    let wanted: HashSet<&str> = files.iter().map(|s| s.as_str()).collect();
    match t {
        ArchiveType::Zip => {
            let Ok(f) = File::open(path) else { return };
            let Ok(mut z) = zip::ZipArchive::new(BufReader::new(f)) else { return };
            for name in files {
                if s.stopped() {
                    return;
                }
                let data = read_zip_entry(&mut z, name);
                s.put(name, data);
            }
        }
        ArchiveType::Tar | ArchiveType::Gzip | ArchiveType::Bzip2 => {
            // Random access on compressed tars is no good idea (see the
            // original note), so they are read front to back.
            let Ok(mut a) = open_tar(path, t) else { return };
            let Ok(entries) = a.entries() else { return };
            for e in entries {
                if s.stopped() {
                    return;
                }
                let Ok(mut e) = e else { return };
                let name = match e.path() {
                    Ok(p) => p.to_string_lossy().replace('\\', "/"),
                    Err(_) => continue,
                };
                if wanted.contains(name.as_str()) {
                    let mut buf = Vec::new();
                    let ok = e.read_to_end(&mut buf).is_ok();
                    s.put(&name, ok.then_some(buf));
                }
            }
        }
        ArchiveType::Rar => {
            let Ok(d) = rar_dir(path) else { return };
            for name in files {
                if s.stopped() {
                    return;
                }
                s.put(name, d.files.get(name).and_then(|p| std::fs::read(p).ok()));
            }
        }
        ArchiveType::SevenZip => {
            let Ok(mut r) = sevenz_rust2::ArchiveReader::open(path, sevenz_rust2::Password::empty()) else {
                return;
            };
            let _ = r.for_each_entries(|entry, reader| {
                if s.stopped() {
                    return Ok(false);
                }
                let name = entry.name().replace('\\', "/");
                if !entry.is_directory() && wanted.contains(name.as_str()) {
                    let mut buf = Vec::new();
                    let ok = reader.read_to_end(&mut buf).is_ok();
                    s.put(&name, ok.then_some(buf));
                } else {
                    // Drain to move on in solid blocks.
                    let _ = std::io::copy(reader, &mut std::io::sink());
                }
                Ok(true)
            });
        }
    }
}

fn read_zip_entry<R: Read + Seek>(z: &mut zip::ZipArchive<R>, name: &str) -> Option<Vec<u8>> {
    let mut f = z.by_name(name).ok()?;
    let mut buf = Vec::with_capacity(f.size() as usize);
    f.read_to_end(&mut buf).ok()?;
    Some(buf)
}

/// Read a single file from an archive synchronously.
pub fn read_single(path: &Path, t: ArchiveType, name: &str) -> Option<Vec<u8>> {
    if t == ArchiveType::Zip {
        let mut z = zip::ZipArchive::new(BufReader::new(File::open(path).ok()?)).ok()?;
        return read_zip_entry(&mut z, name);
    }
    if t == ArchiveType::SevenZip {
        let mut r = sevenz_rust2::ArchiveReader::open(path, sevenz_rust2::Password::empty()).ok()?;
        return r.read_file(name).ok();
    }
    let ex = extract(path, t, vec![name.to_string()]);
    let d = ex.wait(name);
    ex.stop();
    d.map(|a| Arc::try_unwrap(a).unwrap_or_else(|a| (*a).clone()))
}

/// Return (type, num_pages, size) for the archive at <path>.
pub fn get_archive_info(path: &Path) -> Option<(ArchiveType, usize, u64)> {
    let t = archive_mime_type(path)?;
    let files = list_files(path, t).ok()?;
    let pages = files.iter().filter(|f| is_image_name(f)).count();
    let size = std::fs::metadata(path).ok()?.len();
    Some((t, pages, size))
}

/// Pack files into a ZIP archive (the archive editor's "Save as").
/// Images are renamed "NN - <base_name>.ext" so their lexical order matches
/// the list order; other files keep their names.
pub fn pack_zip(images: &[ImageSource], others: &[ImageSource], archive_path: &Path, base_name: &str) -> Result<(), String> {
    let f = File::create(archive_path).map_err(|e| e.to_string())?;
    let mut z = zip::ZipWriter::new(std::io::BufWriter::new(f));
    let width = images.len().to_string().len();
    let mut used: HashSet<String> = HashSet::new();
    let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let deflated = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (i, src) in images.iter().enumerate() {
        let ext = src.extension();
        let name = format!("{:0width$} - {}{}", i + 1, base_name, ext, width = width);
        let data = src.read().ok_or_else(|| format!("Could not read {}", src.display_name()))?;
        z.start_file(&name, stored).map_err(|e| e.to_string())?;
        z.write_all(&data).map_err(|e| e.to_string())?;
        used.insert(name);
    }
    for src in others {
        let mut name = src.display_name();
        while used.contains(&name) {
            name = format!("_{}", name);
        }
        let data = src.read().ok_or_else(|| format!("Could not read {}", name))?;
        z.start_file(&name, deflated).map_err(|e| e.to_string())?;
        z.write_all(&data).map_err(|e| e.to_string())?;
        used.insert(name);
    }
    z.finish().map_err(|e| e.to_string())?;
    Ok(())
}

/// A file that is either on disk or inside the currently open archive.
#[derive(Clone)]
pub enum ImageSource {
    Disk(std::path::PathBuf),
    Memory { name: String, data: Arc<Vec<u8>> },
}

impl ImageSource {
    pub fn read(&self) -> Option<Vec<u8>> {
        match self {
            ImageSource::Disk(p) => std::fs::read(p).ok(),
            ImageSource::Memory { data, .. } => Some((**data).clone()),
        }
    }
    pub fn display_name(&self) -> String {
        match self {
            ImageSource::Disk(p) => p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
            ImageSource::Memory { name, .. } => name.rsplit('/').next().unwrap_or(name).to_string(),
        }
    }
    pub fn extension(&self) -> String {
        let n = self.display_name();
        match n.rsplit_once('.') {
            Some((_, e)) => format!(".{}", e),
            None => String::new(),
        }
    }
    pub fn size(&self) -> u64 {
        match self {
            ImageSource::Disk(p) => std::fs::metadata(p).map(|m| m.len()).unwrap_or(0),
            ImageSource::Memory { data, .. } => data.len() as u64,
        }
    }
}

/// Alphanumeric ("natural") sort key: "1.jpg" < "2.jpg" < "10.jpg".
pub fn alphanumeric_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let ta = tokenize(a);
    let tb = tokenize(b);
    for (x, y) in ta.iter().zip(tb.iter()) {
        let o = match (x, y) {
            (Tok::Num(n1, s1), Tok::Num(n2, s2)) => n1.cmp(n2).then_with(|| s1.len().cmp(&s2.len())),
            (Tok::Num(..), Tok::Text(_)) => Ordering::Less,
            (Tok::Text(_), Tok::Num(..)) => Ordering::Greater,
            (Tok::Text(s1), Tok::Text(s2)) => s1.cmp(s2),
        };
        if o != Ordering::Equal {
            return o;
        }
    }
    ta.len().cmp(&tb.len()).then_with(|| a.cmp(b))
}

enum Tok {
    Num(u128, String),
    Text(String),
}

fn tokenize(s: &str) -> Vec<Tok> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut digits = false;
    for c in s.chars() {
        let d = c.is_ascii_digit();
        if !cur.is_empty() && d != digits {
            out.push(make_tok(&cur, digits));
            cur.clear();
        }
        digits = d;
        cur.push(c);
    }
    if !cur.is_empty() {
        out.push(make_tok(&cur, digits));
    }
    out
}

fn make_tok(s: &str, digits: bool) -> Tok {
    if digits {
        Tok::Num(s.parse::<u128>().unwrap_or(u128::MAX), s.to_string())
    } else {
        Tok::Text(s.to_lowercase())
    }
}

pub fn alphanumeric_sort(v: &mut [String]) {
    v.sort_by(|a, b| alphanumeric_cmp(a, b));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn natural() {
        let mut v: Vec<String> = ["10.jpg", "2.jpg", "1.jpg", "a/b.png", "B.png"].iter().map(|s| s.to_string()).collect();
        alphanumeric_sort(&mut v);
        assert_eq!(v, vec!["1.jpg", "2.jpg", "10.jpg", "a/b.png", "B.png"]);
    }
    #[test]
    fn exts() {
        assert!(is_image_name("x/PAGE.JPG "));
        assert!(!is_image_name("info.txt"));
    }
}
