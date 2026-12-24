//! tests.rs - End-to-end tests of the non-GUI flows with real files.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use image::{Rgba, RgbaImage};

use crate::archive::{self, ArchiveType, ImageSource};
use crate::filehandler::{FileHandler, Nav};
use crate::prefs::Prefs;

fn png(w: u32, h: u32, v: u8) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    RgbaImage::from_pixel(w, h, Rgba([v, 10, 10, 255])).write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

fn pages() -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<_> = [10u8, 2, 1, 3].iter().map(|n| (format!("cap/{n}.png"), png(if *n == 3 { 60 } else { 20 }, 30, *n))).collect();
    v.push(("cap/info.txt".into(), "hola ñ".as_bytes().to_vec()));
    v
}

fn make_zip(p: &Path) {
    let mut z = zip::ZipWriter::new(std::fs::File::create(p).unwrap());
    for (n, d) in pages() {
        z.start_file(n, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(&d).unwrap();
    }
    z.finish().unwrap();
}

fn write_tar<W: Write>(w: W) -> W {
    let mut t = tar::Builder::new(w);
    for (n, d) in pages() {
        let mut h = tar::Header::new_ustar();
        h.set_size(d.len() as u64);
        h.set_mode(0o644);
        t.append_data(&mut h, n, d.as_slice()).unwrap();
    }
    t.into_inner().unwrap()
}

fn make_all(dir: &Path) -> Vec<(PathBuf, ArchiveType)> {
    let f = |n: &str| dir.join(n);
    make_zip(&f("a.cbz"));
    write_tar(std::fs::File::create(f("b.cbt")).unwrap());
    write_tar(flate2::write::GzEncoder::new(std::fs::File::create(f("c.tar.gz")).unwrap(), Default::default())).finish().unwrap();
    write_tar(bzip2::write::BzEncoder::new(std::fs::File::create(f("d.tar.bz2")).unwrap(), Default::default())).finish().unwrap();
    let mut z = sevenz_rust2::ArchiveWriter::create(f("e.cb7")).unwrap();
    for (n, d) in pages() {
        z.push_archive_entry(sevenz_rust2::ArchiveEntry::new_file(&n), Some(d.as_slice())).unwrap();
    }
    z.finish().unwrap();
    vec![
        (f("a.cbz"), ArchiveType::Zip),
        (f("b.cbt"), ArchiveType::Tar),
        (f("c.tar.gz"), ArchiveType::Gzip),
        (f("d.tar.bz2"), ArchiveType::Bzip2),
        (f("e.cb7"), ArchiveType::SevenZip),
    ]
}

#[test]
fn every_format_opens_in_order() {
    let dir = tempfile::tempdir().unwrap();
    for (p, t) in make_all(dir.path()) {
        assert_eq!(archive::archive_mime_type(&p), Some(t), "{p:?}");
        assert_eq!(archive::get_archive_info(&p).unwrap().1, 4);
        let mut fh = FileHandler::new();
        fh.open_file(&p, 1, false, &Prefs::default()).unwrap();
        for (i, v) in [1u8, 2, 3, 10].iter().enumerate() {
            assert_eq!(fh.get_page(i + 1).img.get_pixel(0, 0)[0], *v, "{p:?} page {}", i + 1);
        }
        assert_eq!(fh.get_number_of_comments(), 1);
        assert_eq!(crate::dialogs::decode_text(&fh.get_comment_bytes(1).unwrap()), "hola ñ");
        assert_eq!(archive::read_single(&p, t, "cap/2.png").unwrap(), png(20, 30, 2));
    }
}

#[test]
fn navigation_and_next_archive() {
    let dir = tempfile::tempdir().unwrap();
    make_zip(&dir.path().join("1.cbz"));
    make_zip(&dir.path().join("2.cbz"));
    let mut p = Prefs::default();
    let mut fh = FileHandler::new();
    fh.open_file(&dir.path().join("1.cbz"), 1, true, &p).unwrap();
    assert_eq!(fh.next_page(true, &p), Nav::Changed);
    assert_eq!(fh.get_current_page(), 3);
    assert_eq!(fh.next_page(true, &p), Nav::OpenFile(dir.path().join("2.cbz"), 1));
    p.no_double_page_for_wide_images = true; // page 3 is wide
    assert!(fh.get_virtual_double_page(true, &p));
    fh.open_file(&dir.path().join("2.cbz"), 0, false, &p).unwrap();
    assert_eq!(fh.get_current_page(), 4);
    fh.first_page();
    assert_eq!(fh.previous_page(false, &p), Nav::OpenFile(dir.path().join("1.cbz"), 0));
}

#[test]
fn broken_files_do_not_hang() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("x.cbz");
    make_zip(&p);
    let mut d = std::fs::read(&p).unwrap();
    for b in d.iter_mut().skip(40).take(60) {
        *b ^= 0x5a;
    }
    std::fs::write(&p, d).unwrap();
    let mut fh = FileHandler::new();
    if fh.open_file(&p, 1, false, &Prefs::default()).is_ok() {
        for i in 1..=fh.get_number_of_pages() {
            fh.get_page(i);
        }
    }
    let t = dir.path().join("no.txt");
    std::fs::write(&t, "nope").unwrap();
    assert!(fh.open_file(&t, 1, false, &Prefs::default()).is_err());
}

#[test]
fn editor_saves_and_overwrites() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("a.cbz");
    make_zip(&p);
    let mk = |n: &str, v| ImageSource::Memory { name: n.into(), data: std::sync::Arc::new(png(5, 5, v)) };
    crate::dialogs::save_archive(&[mk("z.png", 7), mk("a.png", 8)], &[mk("x/nota.txt", 1)], &p).unwrap();
    let mut l = archive::list_files(&p, ArchiveType::Zip).unwrap();
    l.sort();
    assert_eq!(l, ["1 - a.png", "2 - a.png", "nota.txt"]);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn thumbnails_store_reuse_and_cleanup() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().join("thumbs");
    let dst = base.join("normal");
    let (a, b) = (dir.path().join("a ñ.png"), dir.path().join("b.png"));
    std::fs::write(&a, png(300, 400, 9)).unwrap();
    std::fs::write(&b, png(300, 400, 9)).unwrap();
    for p in [&a, &b] {
        assert_eq!(crate::thumbnail::get_thumbnail(p, true, &dst).unwrap().dimensions(), (96, 128));
    }
    assert_eq!(crate::thumbnail::count(&base).0, 2);
    std::fs::remove_file(&b).unwrap();
    let pr = Mutex::new(Default::default());
    crate::thumbnail::cleanup(&base, &pr);
    let g = pr.lock().unwrap();
    assert!(g.finished && g.removed == 1);
    assert!(crate::thumbnail::thumbpath(&a, &dst).exists());
}

/// RAR 5 comics made with WinRAR, and the RAR 4 sample of the unrar crate.
#[test]
fn rar_comics_open() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let old = dir.join("rar4.rar");
    assert_eq!(archive::archive_mime_type(&old), Some(ArchiveType::Rar));
    assert_eq!(archive::list_files(&old, ArchiveType::Rar).unwrap(), ["VERSION"]);
    assert!(archive::read_single(&old, ArchiveType::Rar, "VERSION").unwrap().starts_with(b"unrar"));
    for n in ["prueba-rar5.cbr", "prueba-日本.cbr"] {
        let p = dir.join(n);
        assert_eq!(archive::archive_mime_type(&p), Some(ArchiveType::Rar));
        let mut fh = FileHandler::new();
        fh.open_file(&p, 1, false, &Prefs::default()).unwrap();
        assert_eq!(fh.get_number_of_pages(), 3, "{n}");
        for (i, v) in [1u8, 2, 10].iter().enumerate() {
            assert_eq!(fh.get_page(i + 1).img.get_pixel(0, 0)[0], *v, "{n} page {}", i + 1);
        }
        assert_eq!(archive::read_single(&p, ArchiveType::Rar, &fh.get_page_name(2)).unwrap(), png(20, 30, 2));
    }
}

/// Writes the raw pages used to build the fixtures above.
#[test]
#[ignore]
fn write_rar_sources() {
    let d = PathBuf::from(std::env::var("RAR_SRC").unwrap());
    for n in [1u8, 2, 10] {
        std::fs::write(d.join(format!("página {n}.png")), png(20, 30, n)).unwrap();
    }
}

/// Every sentence-like literal of the interface has a Spanish translation.
#[test]
fn spanish_is_complete() {
    crate::i18n::init("es");
    let mut missing = std::collections::BTreeSet::new();
    for src in [
        include_str!("app.rs"),
        include_str!("dialogs.rs"),
        include_str!("librarywin.rs"),
        include_str!("filehandler.rs"),
        include_str!("menu.rs"),
        include_str!("archive.rs"),
        include_str!("library.rs"),
        include_str!("openwith.rs"),
    ] {
        for line in src.lines().filter(|l| !l.trim_start().starts_with("//")) {
            let l = line.replace("\\\"", "\u{1}");
            for s in l.split('"').skip(1).step_by(2) {
                let s = s.replace('\u{1}', "\"");
                let called = l.contains(&format!("tr(\"{s}\")")) || l.contains(&format!("trm(\"{s}\")"));
                if (called || (s.contains(' ') && s.starts_with(|c: char| c.is_uppercase()))) && !crate::i18n::is_translated(&s) {
                    missing.insert(s);
                }
            }
        }
    }
    let names = include_str!("dialogs.rs");
    missing.retain(|s| !names.contains(&format!("(\"{s}\", \"")) && !s.starts_with("Copyright") && !["OK", "Page Up", "Page Down", r"C:\My Files\x.png"].contains(&s.as_str()));
    assert!(missing.is_empty(), "sin traducir: {missing:#?}");
}
/// Regenerates assets/comix.ico from the original SVG.
#[test]
#[ignore]
fn write_icon() {
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let pngs: Vec<Vec<u8>> = sizes
        .iter()
        .map(|&s| {
            let ci = crate::icons::render_logo_svg(s).unwrap();
            let raw: Vec<u8> = ci.pixels().iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
            let mut o = std::io::Cursor::new(Vec::new());
            RgbaImage::from_raw(s, s, raw).unwrap().write_to(&mut o, image::ImageFormat::Png).unwrap();
            o.into_inner()
        })
        .collect();
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut off = 6 + 16 * sizes.len() as u32;
    for (s, p) in sizes.iter().zip(&pngs) {
        ico.extend([*s as u8, *s as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((p.len() as u32).to_le_bytes());
        ico.extend(off.to_le_bytes());
        off += p.len() as u32;
    }
    pngs.iter().for_each(|p| ico.extend(p));
    std::fs::write(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/comix.ico"), ico).unwrap();
}