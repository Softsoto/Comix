//! Tests of what 5.2 added (requests sent to MComix), with real files.

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::archive;
use crate::filehandler::FileHandler;
use crate::imageops;
use crate::prefs::Prefs;

fn png(w: u32, h: u32, v: u8) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba([v, 255 - v, 7, 255]));
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img).write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

fn cbz(pages: u8, extra: &[(&str, &[u8])]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for i in 1..=pages {
        z.start_file(format!("{i:02}.png"), o).unwrap();
        z.write_all(&png(20 + i as u32, 30, i * 10)).unwrap();
    }
    for (n, d) in extra {
        z.start_file(*n, o).unwrap();
        z.write_all(d).unwrap();
    }
    z.finish().unwrap().into_inner()
}

/// Cut <data> in <n> pieces named <base>.001, .002...
fn split(dir: &Path, base: &str, data: &[u8], n: usize) -> Vec<PathBuf> {
    let size = data.len().div_ceil(n);
    data.chunks(size)
        .enumerate()
        .map(|(i, c)| {
            let p = dir.join(format!("{base}.{:03}", i + 1));
            std::fs::write(&p, c).unwrap();
            p
        })
        .collect()
}

#[test]
fn corrupt_preferences_keep_what_can_be_read() {
    // A wrong value loses only that setting: the shortcuts stay.
    let text = r#"{"keybindings": {"next_page": ["J"]}, "thumbnail_size": "grande", "escape_quits": true, "lens_size": 321"#;
    assert!(serde_json::from_str::<Prefs>(text).is_err());
    let fixed = text.to_string() + "}";
    let p = Prefs::salvage(&fixed);
    assert_eq!(p.keybindings.get("next_page"), Some(&vec!["J".to_string()]));
    assert!(p.escape_quits);
    assert_eq!(p.lens_size, 321);
    assert_eq!(p.thumbnail_size, Prefs::default().thumbnail_size);
    // A file that is not even JSON gives the defaults, kept as .bak.
    assert_eq!(Prefs::salvage("{{{").lens_size, Prefs::default().lens_size);
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("preferences.json");
    std::fs::write(&f, "{{{").unwrap();
    crate::prefs::backup_corrupt(&f);
    assert!(!f.exists());
    assert_eq!(std::fs::read_to_string(dir.path().join("preferences.json.bak")).unwrap(), "{{{");
}

#[test]
fn bookmarks_have_notes() {
    // Files written by 5.1 (without notes) still load.
    let old = r#"[{"name":"a.cbz","path":"C:/a.cbz","page":3,"numpages":10,"archive_type":0}]"#;
    let mut v: Vec<crate::bookmarks::Bookmark> = serde_json::from_str(old).unwrap();
    assert_eq!(v[0].note, "");
    assert_eq!(v[0].label(), "a.cbz, (3 / 10)");
    v[0].note = "Aquí empieza la parte del sueño\nsegunda línea".into();
    assert_eq!(v[0].label(), "a.cbz, (3 / 10) — Aquí empieza la parte del sueño");
    let s = serde_json::to_string(&v).unwrap();
    assert!(s.contains("segunda"));
    assert!(!serde_json::to_string(&crate::bookmarks::Bookmark { note: String::new(), ..v[0].clone() }).unwrap().contains("note"));
}

#[test]
fn split_archives_open_as_one() {
    let dir = tempfile::tempdir().unwrap();
    let ci = br#"<ComicInfo><Series>Prueba</Series><Number>2</Number><Writer>Nadie</Writer></ComicInfo>"#;
    let parts = split(dir.path(), "libro.cbz", &cbz(6, &[("ComicInfo.xml", ci)]), 3);
    assert_eq!(parts.len(), 3);
    assert!(!archive::is_secondary_volume(&parts[0]));
    assert!(archive::is_secondary_volume(&parts[2]));
    assert_eq!(archive::first_volume(&parts[2]), parts[0]);
    assert_eq!(archive::archive_mime_type(&parts[0]), Some(archive::ArchiveType::Zip));
    assert_eq!(archive::archive_mime_type(&parts[1]), None);
    assert_eq!(archive::Volumes::open(&parts[0]).unwrap().count(), 3);
    // Opening the second piece opens the whole book.
    let mut fh = FileHandler::new();
    fh.open_file(&parts[1], 1, false, &Prefs::default()).unwrap();
    assert_eq!(fh.get_number_of_pages(), 6);
    assert_eq!(fh.get_path_to_base().as_deref(), Some(parts[0].as_path()));
    for i in 1..=6u8 {
        assert_eq!(fh.get_page(i as usize).img.width(), 20 + i as u32, "page {i}");
    }
    let info = fh.comic_info().unwrap();
    assert_eq!(info.heading().as_deref(), Some("Prueba #2"));
    // The pieces are not offered as "next archive".
    let other = dir.path().join("zz.cbz");
    std::fs::write(&other, cbz(2, &[])).unwrap();
    match fh.next_archive(true, &Prefs::default()) {
        crate::filehandler::Nav::OpenFile(p, _) => assert_eq!(p, other),
        n => panic!("{n:?}"),
    }
}

#[test]
fn split_7z_and_rar_volume_names() {
    let dir = tempfile::tempdir().unwrap();
    let whole = dir.path().join("whole.cb7");
    {
        let mut z = sevenz_rust2::ArchiveWriter::create(&whole).unwrap();
        for i in 1..=4u8 {
            z.push_archive_entry(sevenz_rust2::ArchiveEntry::new_file(&format!("{i}.png")), Some(png(10 + i as u32, 12, i).as_slice())).unwrap();
        }
        z.finish().unwrap();
    }
    let parts = split(dir.path(), "tomo.cb7", &std::fs::read(&whole).unwrap(), 4);
    let mut fh = FileHandler::new();
    fh.open_file(&parts[3], 1, false, &Prefs::default()).unwrap();
    assert_eq!(fh.get_number_of_pages(), 4);
    assert_eq!(fh.get_page(4).img.width(), 14);
    // RAR volumes: the first one is opened (the RAR tools read the rest).
    for (first, later) in [("serie.part1.rar", "serie.part2.rar"), ("serie.part01.cbr", "serie.part12.cbr"), ("viejo.rar", "viejo.r00"), ("viejo2.cbr", "viejo2.r07")] {
        std::fs::write(dir.path().join(first), b"Rar!").unwrap();
        std::fs::write(dir.path().join(later), b"Rar!").unwrap();
        assert_eq!(archive::first_volume(&dir.path().join(later)), dir.path().join(first), "{later}");
        assert!(archive::is_secondary_volume(&dir.path().join(later)));
        assert!(!archive::is_secondary_volume(&dir.path().join(first)));
    }
    // Without the first volume nothing is redirected.
    std::fs::write(dir.path().join("suelto.part3.rar"), b"Rar!").unwrap();
    assert!(!archive::is_secondary_volume(&dir.path().join("suelto.part3.rar")));
}

#[test]
fn jpeg_xl_pages() {
    let jxl = include_bytes!("../tests/fixtures/rojo-verde.jxl");
    assert!(imageops::is_jxl(jxl));
    let d = imageops::decode(jxl).expect("JPEG XL decoded");
    assert_eq!(d.img.dimensions(), (64, 48));
    assert_eq!(d.format_name, "JPEG XL");
    let l = d.img.get_pixel(5, 20);
    let r = d.img.get_pixel(60, 20);
    assert!(l[0] > 240 && l[1] < 15 && l[2] < 15, "{l:?}");
    assert!(r[1] > 240 && r[0] < 15 && r[2] < 15, "{r:?}");
    assert_eq!(imageops::dimensions(jxl), Some((64, 48)));
    // Inside an archive, by its extension.
    assert!(archive::is_image_name("capitulo 1/0001.JXL"));
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("jxl.cbz");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
    z.start_file("0001.jxl", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(jxl).unwrap();
    z.finish().unwrap();
    let mut fh = FileHandler::new();
    fh.open_file(&p, 1, false, &Prefs::default()).unwrap();
    assert_eq!(fh.get_page(1).img.dimensions(), (64, 48));
}

/// A JPEG with <icc> in APP2 markers (split in pieces of 65519 bytes).
fn with_icc(jpeg: &[u8], icc: &[u8]) -> Vec<u8> {
    let chunks: Vec<&[u8]> = icc.chunks(65519).collect();
    let mut out = jpeg[..2].to_vec();
    for (i, c) in chunks.iter().enumerate() {
        let len = (2 + 12 + 2 + c.len()) as u16;
        out.extend_from_slice(&[0xFF, 0xE2]);
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(b"ICC_PROFILE\0");
        out.extend_from_slice(&[(i + 1) as u8, chunks.len() as u8]);
        out.extend_from_slice(c);
    }
    out.extend_from_slice(&jpeg[2..]);
    out
}

fn cmyk_jpeg(px: [u8; 4]) -> Vec<u8> {
    cmyk_jpeg_as(px, jpeg_encoder::ColorType::Cmyk)
}

fn cmyk_jpeg_as(px: [u8; 4], t: jpeg_encoder::ColorType) -> Vec<u8> {
    let data: Vec<u8> = std::iter::repeat_n(px, 16 * 16).flatten().collect();
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, 100).encode(&data, 16, 16, t).unwrap();
    out
}

#[test]
fn cmyk_jpeg_without_profile() {
    // Paper (no ink) is white, full black ink is black.
    // Also YCCK, the way Photoshop saves CMYK (Adobe marker).
    let kinds = [jpeg_encoder::ColorType::Cmyk, jpeg_encoder::ColorType::CmykAsYcck];
    for (px, want, t) in [([0, 0, 0, 0], [255, 255, 255], 0), ([0, 0, 0, 255], [0, 0, 0], 0), ([0, 0, 0, 0], [255, 255, 255], 1), ([255, 0, 0, 0], [0, 255, 255], 1)] {
        let j = cmyk_jpeg_as(px, kinds[t]);
        let d = imageops::decode(&j).unwrap();
        let p = d.img.get_pixel(8, 8);
        for c in 0..3 {
            assert!((p[c] as i32 - want[c] as i32).abs() < 40, "{px:?} -> {p:?}");
        }
    }
}

#[test]
fn colour_profiles() {
    let color = Path::new(r"C:\Windows\System32\spool\drivers\color");
    let (Ok(adobe), Ok(swop)) = (std::fs::read(color.join("AdobeRGB1998.icc")), std::fs::read(color.join("USWebCoatedSWOP.icc"))) else {
        eprintln!("colour_profiles: the profiles of Windows are not here; skipped");
        return;
    };
    // An Adobe RGB page: its colours change when converted to sRGB.
    let img = image::RgbImage::from_pixel(16, 16, image::Rgb([40, 160, 60]));
    let mut j = std::io::Cursor::new(Vec::new());
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut j, 100).encode_image(&img).unwrap();
    let tagged = with_icc(&j.into_inner(), &adobe);
    let on = imageops::decode(&tagged).unwrap().img.get_pixel(8, 8).0;
    let _g = crate::tests_52::CM.lock().unwrap();
    imageops::set_color_management(false);
    let off = imageops::decode(&tagged).unwrap().img.get_pixel(8, 8).0;
    imageops::set_color_management(true);
    assert!((on[1] as i32 - off[1] as i32).abs() >= 5 || (on[0] as i32 - off[0] as i32).abs() >= 5, "on {on:?} off {off:?}");
    // A CMYK scan with its printing profile: cyan ink gives a cyan.
    let cyan = with_icc(&cmyk_jpeg([255, 0, 0, 0]), &swop);
    let p = imageops::decode(&cyan).unwrap().img.get_pixel(8, 8).0;
    assert!(p[0] < 80 && p[1] > 120 && p[2] > 180, "cyan with profile: {p:?}");
}

/// Tests that switch colour management off must not run at the same time.
pub static CM: std::sync::Mutex<()> = std::sync::Mutex::new(());
