//! tests_new.rs - Tests of what was added in 5.1 (formats of MComix,
//! passwords, navigation, shortcuts, library), with real files.

use std::io::Write;
use std::path::Path;

use image::{Rgb, RgbImage, Rgba, RgbaImage};

use crate::archive::{self, ArchiveType};
use crate::filehandler::{FileHandler, Nav};
use crate::prefs::Prefs;

fn png(w: u32, h: u32, v: u8) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    RgbaImage::from_pixel(w, h, Rgba([v, 10, 10, 255])).write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

fn jpeg(w: u32, h: u32, c: [u8; 3]) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    RgbImage::from_pixel(w, h, Rgb(c)).write_to(&mut out, image::ImageFormat::Jpeg).unwrap();
    out.into_inner()
}

/// Pages 1, 2, 3, 10 (stored out of order) and a comment.
fn pages() -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<_> = [10u8, 2, 1, 3].iter().map(|n| (format!("cap/{n}.png"), png(20, 30, *n))).collect();
    v.push(("cap/info.txt".into(), b"hola".to_vec()));
    v
}

fn check_pages(p: &Path, prefs: &Prefs) {
    let mut fh = FileHandler::new();
    fh.open_file(p, 1, false, prefs).unwrap();
    assert_eq!(fh.get_number_of_pages(), 4, "{p:?}");
    for (i, v) in [1u8, 2, 3, 10].iter().enumerate() {
        assert_eq!(fh.get_page(i + 1).img.get_pixel(0, 0)[0], *v, "{p:?} page {}", i + 1);
    }
}

fn tar_bytes() -> Vec<u8> {
    let mut t = tar::Builder::new(Vec::new());
    for (n, d) in pages() {
        let mut h = tar::Header::new_ustar();
        h.set_size(d.len() as u64);
        h.set_mode(0o644);
        t.append_data(&mut h, n, d.as_slice()).unwrap();
    }
    t.into_inner().unwrap()
}

#[test]
fn tar_xz_opens() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("a.tar.xz");
    let mut out = Vec::new();
    lzma_rs::xz_compress(&mut tar_bytes().as_slice(), &mut out).unwrap();
    std::fs::write(&p, out).unwrap();
    assert_eq!(archive::archive_mime_type(&p), Some(ArchiveType::Xz));
    check_pages(&p, &Prefs::default());
    assert_eq!(archive::read_single(&p, ArchiveType::Xz, "cap/2.png").unwrap(), png(20, 30, 2));
}

/// CRC-16/ARC, used by LHA.
fn crc16(d: &[u8]) -> u16 {
    let mut c: u16 = 0;
    for b in d {
        c ^= *b as u16;
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xA001 } else { c >> 1 };
        }
    }
    c
}

/// An LHA archive with stored (-lh0-) files and level 0 headers.
fn make_lha(p: &Path) {
    let mut out = Vec::new();
    for (name, data) in pages() {
        let name = name.replace('/', "\\");
        let mut h = Vec::new();
        h.extend_from_slice(b"-lh0-");
        h.extend((data.len() as u32).to_le_bytes());
        h.extend((data.len() as u32).to_le_bytes());
        h.extend(0x5A21_0000u32.to_le_bytes()); // DOS date and time
        h.push(0x20); // attributes
        h.push(0); // header level
        h.push(name.len() as u8);
        h.extend(name.as_bytes());
        h.extend(crc16(&data).to_le_bytes());
        let sum = h.iter().fold(0u8, |a, b| a.wrapping_add(*b));
        out.push(h.len() as u8);
        out.push(sum);
        out.extend(h);
        out.extend(&data);
    }
    out.push(0);
    std::fs::write(p, out).unwrap();
}

#[test]
fn lha_opens() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("a.lzh");
    make_lha(&p);
    assert_eq!(archive::archive_mime_type(&p), Some(ArchiveType::Lha));
    check_pages(&p, &Prefs::default());
    assert_eq!(archive::read_single(&p, ArchiveType::Lha, "cap/3.png").unwrap(), png(20, 30, 3));
}

/// A PDF whose pages are one JPEG each, of the given colours.
fn make_pdf(p: &Path, colours: &[[u8; 3]]) {
    let n = colours.len();
    let mut objs: Vec<Vec<u8>> = Vec::new();
    objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 3 + i * 3)).collect();
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")).into_bytes());
    for (i, c) in colours.iter().enumerate() {
        let (page, content, img) = (3 + i * 3, 4 + i * 3, 5 + i * 3);
        let _ = page;
        objs.push(
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 60] /Resources << /XObject << /Im {img} 0 R >> >> /Contents {content} 0 R >>")
                .into_bytes(),
        );
        let s = b"q 40 0 0 60 0 0 cm /Im Do Q";
        let mut o = format!("<< /Length {} >>\nstream\n", s.len()).into_bytes();
        o.extend(s);
        o.extend(b"\nendstream");
        objs.push(o);
        let j = jpeg(40, 60, *c);
        let mut o = format!("<< /Type /XObject /Subtype /Image /Width 40 /Height 60 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n", j.len()).into_bytes();
        o.extend(j);
        o.extend(b"\nendstream");
        objs.push(o);
    }
    let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend(o);
        out.extend(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offs {
        out.extend(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    std::fs::write(p, out).unwrap();
}

/// A PDF for the check on a virtual screen (Linux workflow).
#[test]
#[ignore]
fn write_demo_pdf() {
    make_pdf(&Path::new(env!("CARGO_MANIFEST_DIR")).join("target/demo.pdf"), &[[196, 70, 54], [62, 112, 160]]);
}

#[test]
fn pdf_pages_render() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("a.pdf");
    make_pdf(&p, &[[220, 20, 20], [20, 20, 220], [20, 200, 20]]);
    assert_eq!(archive::archive_mime_type(&p), Some(ArchiveType::Pdf));
    assert_eq!(archive::list_files(&p, ArchiveType::Pdf).unwrap().len(), 3);
    let mut fh = FileHandler::new();
    fh.open_file(&p, 1, false, &Prefs::default()).unwrap();
    assert_eq!(fh.get_number_of_pages(), 3);
    for (page, want) in [(1, [220u8, 20, 20]), (2, [20, 20, 220]), (3, [20, 200, 20])] {
        let d = fh.get_page(page);
        // Rendered larger than the 40x60 points of the page.
        assert!(d.img.height() >= 300, "page {page}: {:?}", d.img.dimensions());
        let px = d.img.get_pixel(d.img.width() / 2, d.img.height() / 2);
        for c in 0..3 {
            assert!((px[c] as i32 - want[c] as i32).abs() < 30, "page {page}: {px:?} vs {want:?}");
        }
    }
    // A broken PDF gives a message instead of hanging or crashing.
    std::fs::write(&p, b"%PDF-1.4\ngarbage").unwrap();
    assert!(FileHandler::new().open_file(&p, 1, false, &Prefs::default()).is_err());
}

/// A Mobipocket/KF8 book: record 0 (headers) and the images.
fn make_mobi(p: &Path, images: &[Vec<u8>], drm: bool) {
    let mut r0 = vec![0u8; 16 + 232];
    r0[0..2].copy_from_slice(&1u16.to_be_bytes()); // no compression
    r0[10..12].copy_from_slice(&4096u16.to_be_bytes());
    r0[12..14].copy_from_slice(&(if drm { 2u16 } else { 0 }).to_be_bytes());
    r0[16..20].copy_from_slice(b"MOBI");
    r0[20..24].copy_from_slice(&232u32.to_be_bytes());
    r0[0x6C..0x70].copy_from_slice(&1u32.to_be_bytes()); // first image record
    let mut recs = vec![r0];
    recs.extend(images.iter().cloned());
    recs.push(b"FLIS\0\0\0\x08".to_vec()); // not an image: skipped
    let n = recs.len();
    let mut out = vec![0u8; 78];
    out[..9].copy_from_slice(b"Test_book");
    out[60..68].copy_from_slice(b"BOOKMOBI");
    out[76..78].copy_from_slice(&(n as u16).to_be_bytes());
    let mut off = 78 + n * 8 + 2;
    for (i, r) in recs.iter().enumerate() {
        out.extend((off as u32).to_be_bytes());
        out.extend(((i as u32) * 2).to_be_bytes());
        off += r.len();
    }
    out.extend([0, 0]);
    for r in recs {
        out.extend(r);
    }
    std::fs::write(p, out).unwrap();
}

#[test]
fn azw3_opens_and_drm_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("a.azw3");
    make_mobi(&p, &[png(20, 30, 1), jpeg(20, 30, [200, 0, 0]), png(20, 30, 3)], false);
    assert_eq!(archive::archive_mime_type(&p), Some(ArchiveType::Mobi));
    let mut fh = FileHandler::new();
    fh.open_file(&p, 1, false, &Prefs::default()).unwrap();
    assert_eq!(fh.get_number_of_pages(), 3);
    assert_eq!(fh.get_page(1).img.get_pixel(0, 0)[0], 1);
    assert!(fh.get_page(2).img.get_pixel(5, 5)[0] > 150);
    assert_eq!(fh.get_page(3).img.get_pixel(0, 0)[0], 3);
    make_mobi(&p, &[png(20, 30, 1)], true);
    let e = FileHandler::new().open_file(&p, 1, false, &Prefs::default()).unwrap_err();
    assert!(e.contains("DRM"), "{e}");
}

#[test]
fn encrypted_zip_asks_for_the_password() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("secreto.cbz");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
    let o = zip::write::SimpleFileOptions::default().with_aes_encryption(zip::AesMode::Aes256, "clave");
    for (n, d) in pages() {
        z.start_file(n, o).unwrap();
        z.write_all(&d).unwrap();
    }
    z.finish().unwrap();
    let mut fh = FileHandler::new();
    let e = fh.open_file(&p, 1, false, &Prefs::default()).unwrap_err();
    assert_eq!(e, archive::PW_NEEDED);
    archive::set_password(&p, "mala");
    assert_eq!(fh.open_file(&p, 1, false, &Prefs::default()).unwrap_err(), archive::PW_WRONG);
    archive::set_password(&p, "clave");
    check_pages(&p, &Prefs::default());
    assert_eq!(archive::read_single(&p, ArchiveType::Zip, "cap/10.png").unwrap(), png(20, 30, 10));
}

#[test]
fn encrypted_7z_asks_for_the_password() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("secreto.cb7");
    let mut z = sevenz_rust2::ArchiveWriter::create(&p).unwrap();
    z.set_content_methods(vec![
        sevenz_rust2::encoder_options::AesEncoderOptions::new(sevenz_rust2::Password::from("clave")).into(),
        sevenz_rust2::EncoderMethod::LZMA2.into(),
    ]);
    for (n, d) in pages() {
        z.push_archive_entry(sevenz_rust2::ArchiveEntry::new_file(&n), Some(d.as_slice())).unwrap();
    }
    z.finish().unwrap();
    let e = FileHandler::new().open_file(&p, 1, false, &Prefs::default()).unwrap_err();
    assert!(archive::is_password_error(&e), "{e}");
    archive::set_password(&p, "mala");
    let e = FileHandler::new().open_file(&p, 1, false, &Prefs::default()).unwrap_err();
    assert!(archive::is_password_error(&e), "{e}");
    archive::set_password(&p, "clave");
    check_pages(&p, &Prefs::default());
}

/// Encrypted RAR made with WinRAR (password "clave"); needs unrar or 7-Zip.
#[test]
fn encrypted_rar_asks_for_the_password() {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/prueba-clave.cbr");
    if !p.exists() {
        return;
    }
    let e = FileHandler::new().open_file(&p, 1, false, &Prefs::default()).unwrap_err();
    let tools = ["C:\\Program Files\\7-Zip\\7z.exe", "C:\\Program Files\\WinRAR\\UnRAR.exe", "/usr/bin/7z", "/usr/bin/unrar"].iter().any(|t| Path::new(t).exists());
    assert!(!tools || archive::is_password_error(&e), "{e}");
    if !archive::is_password_error(&e) {
        // No unrar or 7-Zip here: the message says so.
        assert!(e.contains("unrar") || e.contains("7"), "{e}");
        return;
    }
    archive::set_password(&p, "clave");
    let mut fh = FileHandler::new();
    fh.open_file(&p, 1, false, &Prefs::default()).unwrap();
    assert_eq!(fh.get_number_of_pages(), 3);
    assert_eq!(fh.get_page(3).img.get_pixel(0, 0)[0], 10);
    archive::cleanup();
}

fn make_zip(p: &Path) {
    let mut z = zip::ZipWriter::new(std::fs::File::create(p).unwrap());
    for (n, d) in pages() {
        z.start_file(n, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(&d).unwrap();
    }
    z.finish().unwrap();
}

#[test]
fn archives_directories_and_skips() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (dir.path().join("Serie A"), dir.path().join("Serie B"));
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    std::fs::create_dir_all(dir.path().join("Vacía")).unwrap();
    for n in ["1.cbz", "2.cbz", "10.cbz"] {
        make_zip(&a.join(n));
    }
    make_zip(&b.join("x.cbz"));
    let mut p = Prefs::default();
    let mut fh = FileHandler::new();
    fh.open_file(&a.join("2.cbz"), 1, false, &p).unwrap();
    // Natural order: 1, 2, 10.
    assert_eq!(fh.next_archive(true, &p), Nav::OpenFile(a.join("10.cbz"), 1));
    assert_eq!(fh.next_archive(false, &p), Nav::OpenFile(a.join("1.cbz"), 1));
    p.sort_descending = true;
    assert_eq!(fh.next_archive(true, &p), Nav::OpenFile(a.join("1.cbz"), 1));
    p.sort_descending = false;
    // By size: the bigger 10.cbz goes last either way; make 1.cbz the biggest.
    std::fs::OpenOptions::new().append(true).open(a.join("1.cbz")).unwrap().write_all(&[0u8; 5000]).unwrap();
    p.sort_by = crate::prefs::SORT_SIZE;
    // 2.cbz and 10.cbz are the same size (then natural order); 1.cbz is last.
    assert_eq!(fh.next_archive(true, &p), Nav::OpenFile(a.join("10.cbz"), 1));
    fh.open_file(&a.join("10.cbz"), 1, false, &p).unwrap();
    assert_eq!(fh.next_archive(true, &p), Nav::OpenFile(a.join("1.cbz"), 1));
    fh.open_file(&a.join("2.cbz"), 1, false, &p).unwrap();
    p.sort_by = crate::prefs::SORT_NAME;
    // Next and previous directory.
    assert_eq!(fh.next_directory(true, &p), Nav::OpenFile(b.join("x.cbz"), 1));
    fh.open_file(&b.join("x.cbz"), 1, false, &p).unwrap();
    assert_eq!(fh.next_directory(false, &p), Nav::OpenFile(a.join("10.cbz"), 0), "last book of the previous folder, at its end");
    assert_eq!(fh.next_directory(true, &p), Nav::Same, "the empty folder is skipped");
    // Past the last page of the last archive of a folder: next folder.
    fh.open_file(&a.join("10.cbz"), 0, false, &p).unwrap();
    assert_eq!(fh.next_page(false, &p), Nav::OpenFile(b.join("x.cbz"), 1));
    p.auto_open_next_directory = false;
    assert_eq!(fh.next_page(false, &p), Nav::Same);
    // Skipping ten pages stops at the ends.
    fh.open_file(&a.join("1.cbz"), 1, false, &p).unwrap();
    assert!(fh.skip_pages(10));
    assert_eq!(fh.get_current_page(), 4);
    assert!(!fh.skip_pages(10));
    assert!(fh.skip_pages(-10));
    assert_eq!(fh.get_current_page(), 1);
}

#[test]
fn literal_sort_and_first_page_alone() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("a.cbz");
    make_zip(&p);
    let mut prefs = Prefs { archive_sort_literal: true, ..Default::default() };
    let mut fh = FileHandler::new();
    fh.open_file(&p, 1, false, &prefs).unwrap();
    // Literal: 1, 10, 2, 3.
    let order: Vec<u8> = (1..=4).map(|i| fh.get_page(i).img.get_pixel(0, 0)[0]).collect();
    assert_eq!(order, [1, 10, 2, 3]);
    prefs.archive_sort_literal = false;
    prefs.show_first_page_alone = true;
    fh.open_file(&p, 1, true, &prefs).unwrap();
    assert!(fh.get_virtual_double_page(true, &prefs), "the cover is alone");
    // The viewer passes "two pages shown" = false while the cover is alone.
    assert_eq!(fh.next_page(false, &prefs), Nav::Changed);
    assert_eq!(fh.get_current_page(), 2);
    assert!(!fh.get_virtual_double_page(true, &prefs), "then pages go in pairs");
}

#[test]
fn reading_log_resumes() {
    let mut log = crate::bookmarks::ReadingLog::default();
    let p = Path::new("/libros/a.cbz");
    log.set(p, 7, 20);
    assert_eq!(log.resume_page(p), Some(7));
    log.set(p, 20, 20);
    assert_eq!(log.resume_page(p), None, "finished books start again");
    log.set(p, 1, 20);
    assert_eq!(log.resume_page(p), None);
}

#[test]
fn shortcuts_parse_rebind_and_match() {
    use crate::menu::{rebind, Act, Keymap, Shortcut, BINDINGS};
    use egui::{Key, Modifiers};
    // Every default shortcut is valid and used by one action only.
    let mut seen = std::collections::HashMap::new();
    for b in BINDINGS {
        for k in b.defaults {
            let s = Shortcut::parse(k).unwrap_or_else(|| panic!("{k}"));
            assert_eq!(Shortcut::parse(&s.to_config()), Some(s));
            assert!(seen.insert(s.to_config(), b.name).is_none(), "{k} is used twice");
        }
    }
    let mut custom = Default::default();
    let km = Keymap::new(&custom);
    assert_eq!(km.lookup(Key::N, Modifiers::COMMAND), Some(Act::NextArchive));
    assert_eq!(km.lookup(Key::N, Modifiers::COMMAND | Modifiers::SHIFT), Some(Act::NextDirectory));
    assert_eq!(km.lookup(Key::R, Modifiers::SHIFT), Some(Act::Rotate270));
    assert_eq!(km.lookup(Key::R, Modifiers::NONE), Some(Act::Rotate90));
    assert_eq!(km.lookup(Key::Plus, Modifiers::SHIFT), Some(Act::ZoomIn), "+ needs Shift on some keyboards");
    assert_eq!(km.accel(Act::Properties), "Alt+Return");
    // Giving J to "next page" keeps Page Down out; taking R from rotation.
    let taken = rebind(&mut custom, "next_page", Shortcut::parse("R"));
    assert_eq!(taken, Some("_Rotate 90 degrees CW"));
    let km = Keymap::new(&custom);
    assert_eq!(km.lookup(Key::R, Modifiers::NONE), Some(Act::NextPage));
    assert_eq!(km.lookup(Key::PageDown, Modifiers::NONE), None);
    assert!(km.get(Act::Rotate90).is_empty());
    rebind(&mut custom, "next_page", None);
    assert!(Keymap::new(&custom).get(Act::NextPage).is_empty());
}

#[test]
fn animated_gif_frames() {
    use image::codecs::gif::{GifEncoder, Repeat};
    let mut out = Vec::new();
    {
        let mut e = GifEncoder::new(&mut out);
        e.set_repeat(Repeat::Infinite).unwrap();
        for (v, ms) in [(10u8, 100u32), (200, 300)] {
            let f = image::Frame::from_parts(RgbaImage::from_pixel(8, 8, Rgba([v, v, v, 255])), 0, 0, image::Delay::from_numer_denom_ms(ms, 1));
            e.encode_frame(f).unwrap();
        }
    }
    let d = crate::imageops::decode(&out).unwrap();
    assert_eq!(d.frames.len(), 2);
    assert_eq!(d.anim_len(), 400);
    assert_eq!(d.frame_at(50), 0);
    assert_eq!(d.frame_at(150), 1);
    assert_eq!(d.frame_at(450), 0, "loops");
    assert!(d.frame(1).get_pixel(0, 0)[0] > 150);
    // A still image has no frames.
    assert!(crate::imageops::decode(&png(4, 4, 1)).unwrap().frames.is_empty());
}

#[test]
fn invert_colours() {
    let mut img = RgbaImage::from_pixel(2, 2, Rgba([10, 100, 250, 255]));
    crate::imageops::enhance(&mut img, &crate::imageops::Enhance { invert: true, ..Default::default() }, false);
    assert_eq!(*img.get_pixel(0, 0), Rgba([245, 155, 5, 255]));
}

/// Run once by hand: moves a file to the real trash through the viewer
/// and then removes exactly that file from the trash.
#[test]
#[ignore]
fn delete_moves_to_trash_once() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("comix-prueba-papelera-1.cbz");
    let b = dir.path().join("comix-prueba-papelera-2.cbz");
    make_zip(&a);
    make_zip(&b);
    let ctx = egui::Context::default();
    let mut app = crate::app::App::new(&ctx, Prefs { auto_add_to_recent: false, store_last_read_page: false, store_recent_file_info: false, ..Default::default() }, "en".into(), None, 1, false, false);
    app.open_file_at(&a, 1);
    assert!(app.fh.file_loaded);
    app.delete_file(&a);
    assert!(!a.exists(), "moved away");
    assert!(app.fh.file_loaded && app.fh.get_pretty_current_filename() == "comix-prueba-papelera-2.cbz", "goes on with the next archive");
    #[cfg(any(windows, all(unix, not(target_os = "macos"))))]
    {
        let items: Vec<_> = trash::os_limited::list().unwrap().into_iter().filter(|i| i.name.to_string_lossy() == "comix-prueba-papelera-1.cbz").collect();
        assert_eq!(items.len(), 1, "it is in the trash");
        trash::os_limited::purge_all(items).unwrap();
    }
    app.close_file();
}

/// Run once by hand: copies a page to the real clipboard and restores the
/// text that was there.
#[test]
#[ignore]
fn copy_page_to_clipboard_once() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a.cbz");
    make_zip(&a);
    let mut cb = arboard::Clipboard::new().unwrap();
    let before = cb.get_text().ok();
    let ctx = egui::Context::default();
    let mut app = crate::app::App::new(&ctx, Prefs { auto_add_to_recent: false, store_last_read_page: false, store_recent_file_info: false, ..Default::default() }, "en".into(), None, 1, false, false);
    app.open_file_at(&a, 1);
    app.activate(&ctx, crate::menu::Act::CopyPage);
    let img = cb.get_image().unwrap();
    assert_eq!((img.width, img.height), (20, 30));
    assert_eq!(img.bytes[0], 1, "page 1 is copied");
    if let Some(t) = before {
        cb.set_text(t).unwrap();
    }
    app.close_file();
}

#[test]
fn open_with_runs_programs() {
    let img = Path::new("x.png");
    let ok = if cfg!(windows) { "cmd /c rem %f" } else { "true %f" };
    crate::openwith::run(ok, Some(img), None, None).unwrap();
    assert!(crate::openwith::run("comix-no-existe-este-programa %f", Some(img), None, None).is_err());
}

#[test]
fn library_recent_watch_and_sort() {
    let dir = tempfile::tempdir().unwrap();
    let lib = crate::library::LibraryBackend::open_at(&dir.path().join("l.db")).unwrap();
    let books = dir.path().join("comics");
    std::fs::create_dir_all(books.join("sub")).unwrap();
    for n in ["b.cbz", "a.cbz", "sub/c.cbz"] {
        make_zip(&books.join(n));
    }
    std::fs::write(books.join("nota.txt"), "x").unwrap();
    assert!(lib.add_to_recent(&books.join("b.cbz")));
    assert!(lib.add_to_recent(&books.join("a.cbz")));
    assert!(lib.add_to_recent(&books.join("b.cbz")));
    let recent = lib.get_collection_by_name(&crate::library::recent_name()).unwrap();
    let names: Vec<String> = lib.get_books_sorted(Some(recent), None, 0, false).iter().map(|b| lib.get_book_name(*b).unwrap()).collect();
    assert_eq!(names, ["b.cbz", "a.cbz"], "newest first");
    // Watched folder: only the new archive, also in subfolders.
    assert!(lib.add_watch(&books, true));
    assert_eq!(lib.find_new_in_watchlist(), vec![books.join("sub").join("c.cbz")]);
    lib.add_watch(&books, false);
    assert!(lib.find_new_in_watchlist().is_empty());
    lib.remove_watch(&lib.get_watchlist()[0].0);
    assert!(lib.get_watchlist().is_empty());
    // Sorting all books.
    lib.add_book(&books.join("sub/c.cbz"), None);
    let by = |s, d| lib.get_books_sorted(None, None, s, d).iter().map(|b| lib.get_book_name(*b).unwrap()).collect::<Vec<_>>();
    assert_eq!(by(crate::prefs::LIB_SORT_NAME, false), ["a.cbz", "b.cbz", "c.cbz"]);
    assert_eq!(by(crate::prefs::LIB_SORT_NAME, true), ["c.cbz", "b.cbz", "a.cbz"]);
    assert_eq!(by(crate::prefs::LIB_SORT_ADDED, false), ["b.cbz", "a.cbz", "c.cbz"], "same day: in the order they were added");
}
