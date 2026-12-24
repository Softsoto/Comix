//! archive.rs - Archive handling (extract/create).
//!
//! Like the original Extractor, files are extracted in a background thread in
//! a chosen priority order and other threads can wait for a specific file.
//! The revival keeps the extracted data in memory instead of a temp dir and
//! also reads 7z (.cb7), LHA, xz-compressed tar, PDF and AZW3/MOBI books.
//! RAR archives are unpacked to a temporary directory by an external program,
//! as in the original (see rar_dir). PDF pages are rendered with hayro.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::File;
use std::io::{BufReader, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, LazyLock, Mutex};

use crate::i18n::tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArchiveType {
    Zip,
    Rar,
    Tar,
    Gzip,
    Bzip2,
    SevenZip,
    Lha,
    Xz,
    Pdf,
    Mobi,
}

impl ArchiveType {
    pub fn to_int(self) -> i64 {
        // Same numbering as Comix 4 (ZIP, RAR, TAR, GZIP, BZIP2), then the
        // formats added by the revival.
        match self {
            ArchiveType::Zip => 0,
            ArchiveType::Rar => 1,
            ArchiveType::Tar => 2,
            ArchiveType::Gzip => 3,
            ArchiveType::Bzip2 => 4,
            ArchiveType::SevenZip => 5,
            ArchiveType::Lha => 6,
            ArchiveType::Xz => 7,
            ArchiveType::Pdf => 8,
            ArchiveType::Mobi => 9,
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
            6 => ArchiveType::Lha,
            7 => ArchiveType::Xz,
            8 => ArchiveType::Pdf,
            9 => ArchiveType::Mobi,
            _ => return None,
        })
    }
    /// Formats where any file can be read without reading the ones before.
    fn random_access(self) -> bool {
        matches!(self, ArchiveType::Zip | ArchiveType::Rar | ArchiveType::Pdf | ArchiveType::Mobi)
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
        ArchiveType::Lha => tr("LHA archive"),
        ArchiveType::Xz => tr("Xz compressed tar archive"),
        ArchiveType::Pdf => tr("PDF document"),
        ArchiveType::Mobi => tr("Kindle book (AZW3/MOBI)"),
    }
}

/// File name extensions of everything Comix opens as a book.
pub const ARCHIVE_EXTS: &[&str] = &[
    "cbz", "cbr", "cbt", "cb7", "zip", "rar", "tar", "gz", "tgz", "bz2", "tbz", "7z", "lha", "lzh", "xz", "txz", "pdf", "azw3", "mobi",
];

// --------------------------------------------------------------------------
// Archives split in several files (MComix bug #71)
// --------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum VolStyle {
    /// name.partN.rar, with N written with this many digits, and the
    /// extension as written (".rar", ".CBR"...).
    Part(usize, String),
    /// name.rar, name.r00, name.r01...
    OldRar,
    /// name.7z.001, name.cbz.002... (cut into pieces by 7-Zip and others)
    Numbered,
}

/// (stem, volume number from 1, naming style) of a file whose name looks
/// like a volume of a split archive.
fn volume_info(path: &Path) -> Option<(String, u32, VolStyle)> {
    let name = path.file_name()?.to_str()?;
    let low = name.to_ascii_lowercase();
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    for ext in [".rar", ".cbr"] {
        if let Some(stem) = low.strip_suffix(ext) {
            if let Some(i) = stem.rfind(".part") {
                let d = &stem[i + 5..];
                if digits(d) && d.len() <= 4 {
                    return Some((name[..i].to_string(), d.parse().ok()?, VolStyle::Part(d.len(), name[name.len() - 4..].to_string())));
                }
            }
        }
    }
    let (stem, ext) = low.rsplit_once('.')?;
    let stem = &name[..stem.len()];
    if ext.len() == 3 && ext.starts_with('r') && digits(&ext[1..]) {
        return Some((stem.to_string(), ext[1..].parse::<u32>().ok()? + 2, VolStyle::OldRar));
    }
    if ext.len() == 3 && digits(ext) {
        let n: u32 = ext.parse().ok()?;
        return (n >= 1).then(|| (stem.to_string(), n, VolStyle::Numbered));
    }
    None
}

fn volume_path(path: &Path, stem: &str, n: u32, style: &VolStyle) -> PathBuf {
    let name = match style {
        VolStyle::Part(w, ext) => format!("{stem}.part{n:0w$}{ext}"),
        VolStyle::OldRar if n == 1 => {
            if path.with_file_name(format!("{stem}.cbr")).is_file() { format!("{stem}.cbr") } else { format!("{stem}.rar") }
        }
        VolStyle::OldRar => format!("{stem}.r{:02}", n - 2),
        VolStyle::Numbered => format!("{stem}.{n:03}"),
    };
    path.with_file_name(name)
}

/// The first volume of a split archive (the file to open), or <path>.
pub fn first_volume(path: &Path) -> PathBuf {
    match volume_info(path) {
        Some((stem, n, style)) if n > 1 => {
            let first = volume_path(path, &stem, 1, &style);
            if first.is_file() { first } else { path.to_path_buf() }
        }
        _ => path.to_path_buf(),
    }
}

/// True for the second and later volumes of a split archive, which are
/// skipped when going to the next archive and in the library.
pub fn is_secondary_volume(path: &Path) -> bool {
    matches!(volume_info(path), Some((stem, n, style)) if n > 1 && volume_path(path, &stem, 1, &style).is_file())
}

/// The pieces of a ".001" archive read as one file; any other file is read
/// as it is (RAR tools join their own volumes).
pub struct Volumes {
    parts: Vec<(File, u64)>,
    pos: u64,
    len: u64,
}

impl Volumes {
    pub fn open(path: &Path) -> std::io::Result<Volumes> {
        let mut paths = vec![path.to_path_buf()];
        if let Some((stem, 1, VolStyle::Numbered)) = volume_info(path) {
            for n in 2..10000 {
                let p = volume_path(path, &stem, n, &VolStyle::Numbered);
                if !p.is_file() {
                    break;
                }
                paths.push(p);
            }
        }
        let mut parts = Vec::new();
        for p in paths {
            let f = File::open(&p)?;
            let l = f.metadata()?.len();
            parts.push((f, l));
        }
        let len = parts.iter().map(|p| p.1).sum();
        Ok(Volumes { parts, pos: 0, len })
    }

    pub fn count(&self) -> usize {
        self.parts.len()
    }
}

impl Read for Volumes {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let mut start = 0u64;
        for (f, l) in &mut self.parts {
            if self.pos < start + *l {
                f.seek(std::io::SeekFrom::Start(self.pos - start))?;
                let max = ((start + *l - self.pos) as usize).min(buf.len());
                let n = f.read(&mut buf[..max])?;
                self.pos += n as u64;
                return Ok(n);
            }
            start += *l;
        }
        Ok(0)
    }
}

impl Seek for Volumes {
    fn seek(&mut self, to: std::io::SeekFrom) -> std::io::Result<u64> {
        let p = match to {
            std::io::SeekFrom::Start(p) => p as i128,
            std::io::SeekFrom::End(o) => self.len as i128 + o as i128,
            std::io::SeekFrom::Current(o) => self.pos as i128 + o as i128,
        };
        if p < 0 {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "seek before start"));
        }
        self.pos = p as u64;
        Ok(self.pos)
    }
}

// --------------------------------------------------------------------------
// Passwords
// --------------------------------------------------------------------------

/// Error text meaning "ask the user for the password of this archive".
pub const PW_NEEDED: &str = "\u{1}password-needed";
/// Error text meaning "the password given for this archive is wrong".
pub const PW_WRONG: &str = "\u{1}password-wrong";

static PASSWORDS: LazyLock<Mutex<HashMap<PathBuf, String>>> = LazyLock::new(Default::default);

fn pw_key(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Remember the password of <path> for the rest of the session.
pub fn set_password(path: &Path, pw: &str) {
    PASSWORDS.lock().unwrap().insert(pw_key(path), pw.to_string());
    // A RAR unpacked without the password must be unpacked again.
    let mut last = LAST_RAR.lock().unwrap();
    if last.as_ref().is_some_and(|d| d.key.0 == pw_key(path)) {
        *last = None;
    }
}

pub fn password(path: &Path) -> Option<String> {
    let k = pw_key(path);
    if let Some(p) = PASSWORDS.lock().unwrap().get(&k) {
        return Some(p.clone());
    }
    // A password the user asked to remember (secrets.rs).
    let p = crate::secrets::recall(path)?;
    PASSWORDS.lock().unwrap().insert(k, p.clone());
    Some(p)
}

pub fn is_password_error(e: &str) -> bool {
    e.ends_with(PW_NEEDED) || e.ends_with(PW_WRONG)
}

fn pw_error(path: &Path) -> String {
    if password(path).is_some() { PW_WRONG } else { PW_NEEDED }.to_string()
}

const IMAGE_EXTS: &[&str] = &["jpg", "jpeg", "png", "gif", "tif", "tiff", "webp", "bmp", "jxl"];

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
    // The later volumes of a split archive are read through the first one.
    if is_secondary_volume(path) {
        return None;
    }
    let mut f = File::open(path).ok()?;
    if !f.metadata().ok()?.is_file() {
        return None;
    }
    let mut head = [0u8; 1024];
    let n = f.read(&mut head).ok()?;
    let head = &head[..n];
    if head.starts_with(b"PK\x03\x04") || head.starts_with(b"PK\x05\x06") || head.starts_with(b"PK\x07\x08") {
        return Some(ArchiveType::Zip);
    }
    if head.starts_with(b"%PDF-") {
        return Some(ArchiveType::Pdf);
    }
    if n >= 78 && &head[60..68] == b"BOOKMOBI" {
        return Some(ArchiveType::Mobi);
    }
    if head.starts_with(&[0xFD, b'7', b'z', b'X', b'Z', 0]) {
        return Some(ArchiveType::Xz);
    }
    if n >= 21 && head[2] == b'-' && head[6] == b'-' && [&b"lh"[..], b"lz", b"pm"].contains(&&head[3..5]) {
        return Some(ArchiveType::Lha);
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
    // PDF allows some junk before its header.
    if head.windows(5).any(|w| w == b"%PDF-") {
        return Some(ArchiveType::Pdf);
    }
    // Self-extracting / prefixed zip: zip crate can find the central dir.
    if zip::ZipArchive::new(BufReader::new(Volumes::open(path).ok()?)).is_ok() {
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
    let mut f = BufReader::new(Volumes::open(path)?);
    let r: Box<dyn Read + Send> = match t {
        ArchiveType::Gzip => Box::new(flate2::read::GzDecoder::new(f)),
        ArchiveType::Bzip2 => Box::new(bzip2::read::BzDecoder::new(f)),
        ArchiveType::Xz => {
            // lzma-rs has no streaming xz reader: comics fit in memory.
            let mut out = Vec::new();
            lzma_rs::xz_decompress(&mut f, &mut out).map_err(|e| std::io::Error::other(e.to_string()))?;
            Box::new(std::io::Cursor::new(out))
        }
        _ => Box::new(f),
    };
    Ok(tar::Archive::new(r))
}

fn is_tar_type(t: ArchiveType) -> bool {
    matches!(t, ArchiveType::Tar | ArchiveType::Gzip | ArchiveType::Bzip2 | ArchiveType::Xz)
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
fn rar_commands(path: &Path, pw: Option<&str>) -> Vec<Command> {
    let mut v = Vec::new();
    let mut tar = |exe: PathBuf| {
        if let Ok(f) = File::open(path) {
            let mut c = Command::new(exe);
            c.args(["-x", "-f", "-"]).stdin(f);
            v.push(c);
        }
    };
    // libarchive cannot decrypt RAR, so it is only tried without a password.
    if pw.is_none() {
        if cfg!(windows) {
            let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
            tar(root.join("System32").join("tar.exe"));
        } else {
            tar("bsdtar".into());
        }
    }
    let pf = |p: &str| ["ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(std::env::var_os).map(|d| PathBuf::from(d).join(p)).find(|p| p.is_file());
    let (mut unrar, mut seven) = (PathBuf::from("unrar"), PathBuf::from("7z"));
    if cfg!(windows) {
        unrar = pf("WinRAR\\UnRAR.exe").unwrap_or(unrar);
        seven = pf("7-Zip\\7z.exe").unwrap_or(seven);
    }
    let p = match pw {
        Some(p) => format!("-p{p}"),
        None => "-p-".into(),
    };
    let mut c = Command::new(unrar);
    c.args(["x", "-o+", &p, "-idp", "--"]).arg(path).stdin(Stdio::null());
    v.push(c);
    let mut c = Command::new(seven);
    // 7z wants a non-empty password to fail instead of asking for one.
    let p7 = match pw {
        Some(p) => format!("-p{p}"),
        None => "-p\u{1}".into(),
    };
    c.args(["x", "-y", &p7, "--"]).arg(path).stdin(Stdio::null());
    v.push(c);
    v
}

/// True if a RAR tool's messages say that the archive is encrypted.
fn mentions_password(out: &[u8]) -> bool {
    let s = String::from_utf8_lossy(out).to_lowercase();
    ["password", "crypt", "passphrase", "contraseña"].iter().any(|w| s.contains(w))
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
    let pw = password(&path);
    let (mut started, mut encrypted) = (false, false);
    let mut partial: Option<RarDir> = None;
    for mut cmd in rar_commands(&path, pw.as_deref()) {
        let dir = crate::prefs::temp_dir().join(format!("comix-rar-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let mut d = RarDir { key: key.clone(), dir: dir.clone(), files: HashMap::new() };
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        // A locale that is not installed makes bsdtar and unrar skip names
        // with accents; C.UTF-8 always exists, and keeps their messages in
        // English for mentions_password().
        #[cfg(unix)]
        cmd.env("LC_ALL", "C.UTF-8");
        let Ok(out) = cmd.current_dir(&dir).output() else { continue };
        started = true;
        walk(&dir, &dir, &mut d.files);
        if !out.status.success() && (mentions_password(&out.stderr) || mentions_password(&out.stdout)) {
            // Files of an encrypted archive come out empty or broken.
            encrypted = true;
            continue;
        }
        if out.status.success() {
            let d = Arc::new(d);
            *LAST_RAR.lock().unwrap() = Some(d.clone());
            return Ok(d);
        }
        // A damaged archive still shows the pages that could be unpacked,
        // but only if no other program reads it whole: old libarchive fails
        // on encrypted RAR5 without saying so and leaves pieces behind.
        let some_data = d.files.values().any(|p| std::fs::metadata(p).is_ok_and(|m| m.len() > 0));
        if some_data && partial.is_none() {
            partial = Some(d);
        }
    }
    if !encrypted {
        if let Some(d) = partial {
            let d = Arc::new(d);
            *LAST_RAR.lock().unwrap() = Some(d.clone());
            return Ok(d);
        }
    }
    Err(if encrypted {
        pw_error(&path)
    } else if pw.is_some() && !started {
        tr("Encrypted RAR archives need unrar or 7-Zip.")
    } else if started {
        tr("The RAR archive could not be read.")
    } else {
        tr("No program able to read RAR archives was found (bsdtar, unrar or 7z).")
    })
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
            let z = zip::ZipArchive::new(BufReader::new(Volumes::open(path).map_err(|e| e.to_string())?))
                .map_err(|e| e.to_string())?;
            Ok(z.file_names()
                .filter_map(|n| n.ok())
                .filter(|n| !n.ends_with('/') && !n.ends_with('\\'))
                .map(|s| s.to_string())
                .collect())
        }
        ArchiveType::Tar | ArchiveType::Gzip | ArchiveType::Bzip2 | ArchiveType::Xz => {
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
            let r = open_7z(path)?;
            Ok(r.archive()
                .files
                .iter()
                .filter(|f| !f.is_directory())
                .map(|f| f.name().replace('\\', "/"))
                .collect())
        }
        ArchiveType::Lha => {
            let mut out = Vec::new();
            lha_each(path, |name, _| {
                out.push(name.to_string());
                true
            })?;
            Ok(out)
        }
        ArchiveType::Pdf => {
            let pdf = open_pdf(path)?;
            Ok((1..=pdf.pages().len()).map(pdf_page_name).collect())
        }
        ArchiveType::Mobi => {
            let data = std::fs::read(path).map_err(|e| e.to_string())?;
            Ok(mobi_images(&data)?.into_iter().map(|(n, _)| n).collect())
        }
    }
}

fn open_7z(path: &Path) -> Result<sevenz_rust2::ArchiveReader<Volumes>, String> {
    let pw = password(path).map(|p| sevenz_rust2::Password::from(p.as_str())).unwrap_or_else(sevenz_rust2::Password::empty);
    let v = Volumes::open(path).map_err(|e| e.to_string())?;
    sevenz_rust2::ArchiveReader::new(v, pw).map_err(|e| match e {
        sevenz_rust2::Error::PasswordRequired | sevenz_rust2::Error::MaybeBadPassword(_) => pw_error(path),
        e => e.to_string(),
    })
}

/// Check that the pages of an encrypted archive can be read, before showing
/// it: Err(PW_NEEDED / PW_WRONG) means the user must give a password.
pub fn check_password(path: &Path, t: ArchiveType, first: &str) -> Result<(), String> {
    match t {
        ArchiveType::Zip => {
            let mut z = zip::ZipArchive::new(BufReader::new(Volumes::open(path).map_err(|e| e.to_string())?)).map_err(|e| e.to_string())?;
            let r = match password(path) {
                Some(pw) => z.by_name_decrypt(first, pw.as_bytes()).map(drop),
                None => z.by_name(first).map(drop),
            };
            match r {
                Err(zip::result::ZipError::UnsupportedArchive(m)) if m == zip::result::ZipError::PASSWORD_REQUIRED => Err(pw_error(path)),
                Err(zip::result::ZipError::InvalidPassword) => Err(PW_WRONG.into()),
                _ => Ok(()),
            }
        }
        ArchiveType::SevenZip => {
            let mut r = open_7z(path)?;
            match r.read_file(first) {
                Err(sevenz_rust2::Error::PasswordRequired) | Err(sevenz_rust2::Error::MaybeBadPassword(_)) => Err(pw_error(path)),
                _ => Ok(()),
            }
        }
        _ => Ok(()),
    }
}

// --------------------------------------------------------------------------
// LHA, PDF and Kindle books
// --------------------------------------------------------------------------

/// Call <f> with the name of each file of an LHA archive and the reader
/// positioned on its data, until <f> returns false.
fn lha_each(path: &Path, mut f: impl FnMut(&str, &mut delharc::LhaDecodeReader<File>) -> bool) -> Result<(), String> {
    let mut r = delharc::parse_file(path).map_err(|e| e.to_string())?;
    loop {
        if !r.header().is_directory() {
            let name = r.header().parse_pathname_to_str().replace('\\', "/");
            if !f(&name, &mut r) {
                return Ok(());
            }
        }
        match r.next_file() {
            Ok(true) => {}
            Ok(false) => return Ok(()),
            Err(e) => return Err(e.to_string()),
        }
    }
}

fn lha_read(r: &mut delharc::LhaDecodeReader<File>) -> Option<Vec<u8>> {
    if !r.is_decoder_supported() {
        return None;
    }
    let mut buf = Vec::new();
    r.read_to_end(&mut buf).ok()?;
    r.crc_check().ok()?;
    Some(buf)
}

fn pdf_page_name(n: usize) -> String {
    format!("{n:04}.jpg")
}

fn open_pdf(path: &Path) -> Result<hayro::hayro_syntax::Pdf, String> {
    use hayro::hayro_syntax::{LoadPdfError, Pdf};
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let pw = password(path);
    match Pdf::new_with_password(data, pw.as_deref().unwrap_or("")) {
        Ok(p) if p.pages().is_empty() => Err(tr("The PDF document could not be read.")),
        Ok(p) => Ok(p),
        Err(LoadPdfError::Decryption(_)) => Err(pw_error(path)),
        Err(_) => Err(tr("The PDF document could not be read.")),
    }
}

/// Render page <index> (0-based) at about 2200 px of height, as a JPEG.
fn pdf_render<'a>(pdf: &'a hayro::hayro_syntax::Pdf, cache: &hayro::RenderCache<'a>, index: usize) -> Option<Vec<u8>> {
    let page = pdf.pages().get(index)?;
    let (w, h) = page.render_dimensions();
    let scale = (2200.0 / h.max(1.0)).min(4000.0 / w.max(1.0)).clamp(0.5, 6.0);
    let settings = hayro::PixmapSettings { x_scale: scale, y_scale: scale, bg_color: hayro::vello_cpu::color::palette::css::WHITE };
    let pix = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        hayro::render(page, cache, &Default::default(), &hayro::RenderSettings::default(), &settings)
    }))
    .ok()?;
    let img = image::RgbaImage::from_raw(pix.width() as u32, pix.height() as u32, pix.data_as_u8_slice().to_vec())?;
    let rgb = image::DynamicImage::ImageRgba8(img).to_rgb8();
    let mut out = std::io::Cursor::new(Vec::new());
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92).encode_image(&rgb).ok()?;
    Some(out.into_inner())
}

/// Image records of a Mobipocket/KF8 (AZW3) book, in reading order, with
/// the name they get as pages. Books with DRM are refused.
pub fn mobi_images(d: &[u8]) -> Result<Vec<(String, std::ops::Range<usize>)>, String> {
    let bad = || tr("The book could not be read.");
    let u16be = |o: usize| d.get(o..o + 2).map(|b| u16::from_be_bytes([b[0], b[1]]) as usize);
    let u32be = |o: usize| d.get(o..o + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize);
    if d.get(60..68) != Some(b"BOOKMOBI") {
        return Err(bad());
    }
    let n = u16be(76).ok_or_else(bad)?;
    let offs: Vec<usize> = (0..n).map(|i| u32be(78 + i * 8)).collect::<Option<_>>().ok_or_else(bad)?;
    let rec = |i: usize| -> Option<std::ops::Range<usize>> {
        let s = *offs.get(i)?;
        let e = offs.get(i + 1).copied().unwrap_or(d.len()).min(d.len());
        (s < e).then_some(s..e)
    };
    let r0 = rec(0).ok_or_else(bad)?.start;
    if u16be(r0 + 12).ok_or_else(bad)? != 0 {
        return Err(tr("This book is protected with DRM and cannot be read."));
    }
    let mut first = 1;
    let mut thumb = None;
    if d.get(r0 + 16..r0 + 20) == Some(b"MOBI") {
        let hl = u32be(r0 + 20).unwrap_or(0);
        if let Some(fi) = u32be(r0 + 0x6C).filter(|&f| f > 0 && f < n) {
            first = fi;
        }
        // EXTH record 202 points at the thumbnail, a copy of the cover.
        let ex = r0 + 16 + hl;
        if u32be(r0 + 0x80).unwrap_or(0) & 0x40 != 0 && d.get(ex..ex + 4) == Some(b"EXTH") {
            let count = u32be(ex + 8).unwrap_or(0);
            let mut p = ex + 12;
            for _ in 0..count.min(10000) {
                let (Some(t), Some(l)) = (u32be(p), u32be(p + 4)) else { break };
                if t == 202 && l >= 12 {
                    thumb = u32be(p + 8).map(|o| first + o);
                }
                p += l.max(8);
            }
        }
    }
    let mut out = Vec::new();
    for i in first..n {
        let Some(r) = rec(i) else { continue };
        if Some(i) == thumb {
            continue;
        }
        let ext = match image::guess_format(&d[r.clone()]) {
            Ok(image::ImageFormat::Jpeg) => "jpg",
            Ok(image::ImageFormat::Png) => "png",
            Ok(image::ImageFormat::Gif) => "gif",
            Ok(image::ImageFormat::Bmp) => "bmp",
            _ => continue,
        };
        out.push((format!("{:04}.{ext}", out.len() + 1), r));
    }
    Ok(out)
}

/// Shared state between the extracting thread and its readers.
pub struct Extracted {
    files: Mutex<HashMap<String, Option<Arc<Vec<u8>>>>>,
    cond: Condvar,
    finished: AtomicBool,
    stop: AtomicBool,
    /// Files someone is waiting for, extracted next where the format allows.
    wanted: Mutex<VecDeque<String>>,
}

impl Extracted {
    fn new() -> Arc<Self> {
        Arc::new(Extracted {
            files: Mutex::new(HashMap::new()),
            cond: Condvar::new(),
            finished: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            wanted: Mutex::new(VecDeque::new()),
        })
    }

    fn put(&self, name: &str, data: Option<Vec<u8>>) {
        let mut g = self.files.lock().unwrap();
        g.insert(name.to_string(), data.map(Arc::new));
        self.cond.notify_all();
    }

    fn has(&self, name: &str) -> bool {
        self.files.lock().unwrap().contains_key(name)
    }

    /// Next file to extract: a wanted one first, then the given order.
    fn next(&self, order: &[String], i: &mut usize) -> Option<String> {
        while let Some(w) = self.wanted.lock().unwrap().pop_front() {
            if !self.has(&w) {
                return Some(w);
            }
        }
        while *i < order.len() && self.has(&order[*i]) {
            *i += 1;
        }
        order.get(*i).cloned()
    }

    /// Block until the file <name> has been extracted (or the extraction
    /// ended). Returns None for broken/missing files.
    pub fn wait(&self, name: &str) -> Option<Arc<Vec<u8>>> {
        let mut g = self.files.lock().unwrap();
        if !g.contains_key(name) && !self.finished.load(Ordering::SeqCst) {
            let mut w = self.wanted.lock().unwrap();
            if !w.iter().any(|x| x == name) {
                w.push_front(name.to_string());
            }
        }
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

/// Extract in priority order, wanted files first (random access formats).
fn extract_ordered(files: &[String], s: &Extracted, mut get: impl FnMut(&str) -> Option<Vec<u8>>) {
    let mut i = 0;
    while !s.stopped() {
        let Some(name) = s.next(files, &mut i) else { return };
        let data = get(&name);
        s.put(&name, data);
    }
}

fn extract_thread(path: &Path, t: ArchiveType, files: &[String], s: &Extracted) {
    let wanted: HashSet<&str> = files.iter().map(|s| s.as_str()).collect();
    match t {
        ArchiveType::Zip => {
            let Ok(f) = Volumes::open(path) else { return };
            let Ok(mut z) = zip::ZipArchive::new(BufReader::new(f)) else { return };
            let pw = password(path);
            extract_ordered(files, s, |name| read_zip_entry(&mut z, name, pw.as_deref()));
        }
        ArchiveType::Pdf => {
            let Ok(pdf) = open_pdf(path) else { return };
            let cache = hayro::RenderCache::new();
            extract_ordered(files, s, |name| {
                let n: usize = name.split('.').next()?.parse().ok()?;
                pdf_render(&pdf, &cache, n.checked_sub(1)?)
            });
        }
        ArchiveType::Mobi => {
            let Ok(data) = std::fs::read(path) else { return };
            let Ok(imgs) = mobi_images(&data) else { return };
            let map: HashMap<String, std::ops::Range<usize>> = imgs.into_iter().collect();
            extract_ordered(files, s, |name| map.get(name).map(|r| data[r.clone()].to_vec()));
        }
        ArchiveType::Lha => {
            // Compressed streams: read front to back, like tar.
            let _ = lha_each(path, |name, r| {
                if s.stopped() {
                    return false;
                }
                if wanted.contains(name) {
                    s.put(name, lha_read(r));
                }
                true
            });
        }
        ArchiveType::Tar | ArchiveType::Gzip | ArchiveType::Bzip2 | ArchiveType::Xz => {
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
            extract_ordered(files, s, |name| d.files.get(name).and_then(|p| std::fs::read(p).ok()));
        }
        ArchiveType::SevenZip => {
            let Ok(mut r) = open_7z(path) else {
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

fn read_zip_entry<R: Read + Seek>(z: &mut zip::ZipArchive<R>, name: &str, pw: Option<&str>) -> Option<Vec<u8>> {
    let mut f = match pw {
        Some(p) => z.by_name_decrypt(name, p.as_bytes()).ok()?,
        None => z.by_name(name).ok()?,
    };
    let mut buf = Vec::with_capacity(f.size() as usize);
    f.read_to_end(&mut buf).ok()?;
    Some(buf)
}

/// Read a single file from an archive synchronously.
pub fn read_single(path: &Path, t: ArchiveType, name: &str) -> Option<Vec<u8>> {
    if t == ArchiveType::Zip {
        let mut z = zip::ZipArchive::new(BufReader::new(Volumes::open(path).ok()?)).ok()?;
        return read_zip_entry(&mut z, name, password(path).as_deref());
    }
    if t == ArchiveType::SevenZip {
        return open_7z(path).ok()?.read_file(name).ok();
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
        let data = src.read().ok_or_else(|| crate::app::fmt1("Could not read %s", &src.display_name()))?;
        z.start_file(&name, stored).map_err(|e| e.to_string())?;
        z.write_all(&data).map_err(|e| e.to_string())?;
        used.insert(name);
    }
    for src in others {
        let mut name = src.display_name();
        while used.contains(&name) {
            name = format!("_{}", name);
        }
        let data = src.read().ok_or_else(|| crate::app::fmt1("Could not read %s", &name))?;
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
