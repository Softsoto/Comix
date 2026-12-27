//! uitest.rs - Drives the real interface without a window or a GPU: events
//! are injected, secondary windows are run as child viewports, and frames are
//! rasterised on the CPU into target/ui/*.png.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use egui::epaint::{ImageData, Primitive, Shape};
use egui::{pos2, vec2, Color32, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, TextureId, Vec2, ViewportId, ViewportInfo};
use image::{Rgba, RgbaImage};

use super::App;
use crate::menu::Act;
use crate::prefs::Prefs;

const MAIN: &str = "main";

#[derive(Default)]
struct World {
    textures: HashMap<TextureId, Tex>,
    events: HashMap<String, Vec<Event>>,
    close: Option<String>,
    texts: HashMap<String, Vec<(String, Rect)>>,
    shots: HashMap<String, RgbaImage>,
    seen: Vec<String>,
    capture: bool,
    time: f64,
    ppp: f32,
}

thread_local!(static W: RefCell<World> = RefCell::new(World::default()));

fn apply_textures(w: &mut World, d: &egui::TexturesDelta) {
    for (id, deltas) in &d.set {
        for delta in deltas {
            let ImageData::Color(img) = &delta.image;
            let [iw, ih] = img.resolution();
            match delta.pos {
                None => {
                    w.textures.insert(*id, Tex { size: [iw, ih], px: img.pixels().to_vec() });
                }
                Some([x, y]) => {
                    if let Some(t) = w.textures.get_mut(id) {
                        for j in 0..ih {
                            let o = (y + j) * t.size[0] + x;
                            t.px[o..o + iw].copy_from_slice(&img.pixels()[j * iw..(j + 1) * iw]);
                        }
                    }
                }
            }
        }
    }
}

struct Tex {
    size: [usize; 2],
    px: Vec<Color32>,
}

fn sample(t: &Tex, u: f32, v: f32) -> [f32; 4] {
    let (w, h) = (t.size[0] as f32, t.size[1] as f32);
    let (x, y) = ((u * w - 0.5).clamp(0.0, w - 1.0), (v * h - 0.5).clamp(0.0, h - 1.0));
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(t.size[0] - 1), (y0 + 1).min(t.size[1] - 1));
    let (fx, fy) = (x.fract(), y.fract());
    let px = |x: usize, y: usize| t.px[y * t.size[0] + x].to_array();
    let (a, b, c, d) = (px(x0, y0), px(x1, y0), px(x0, y1), px(x1, y1));
    std::array::from_fn(|i| {
        let top = a[i] as f32 * (1.0 - fx) + b[i] as f32 * fx;
        let bot = c[i] as f32 * (1.0 - fx) + d[i] as f32 * fx;
        top * (1.0 - fy) + bot * fy
    })
}

fn rasterise(w: &World, prims: Vec<egui::ClippedPrimitive>, size: [u32; 2], ppp: f32) -> RgbaImage {
    let mut out = RgbaImage::from_pixel(size[0], size[1], Rgba([0, 0, 0, 255]));
    for p in prims {
        let Primitive::Mesh(m) = p.primitive else { continue };
        let Some(tex) = w.textures.get(&m.texture_id) else { continue };
        let c = p.clip_rect;
        let cx0 = (c.left() * ppp).round().max(0.0) as i32;
        let cy0 = (c.top() * ppp).round().max(0.0) as i32;
        let cx1 = (c.right() * ppp).round().min(size[0] as f32) as i32;
        let cy1 = (c.bottom() * ppp).round().min(size[1] as f32) as i32;
        for t in m.indices.chunks_exact(3) {
            let mut v = [m.vertices[t[0] as usize], m.vertices[t[1] as usize], m.vertices[t[2] as usize]];
            let edge = |a: Pos2, b: Pos2, p: Pos2| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
            for q in &mut v {
                q.pos = pos2(q.pos.x * ppp, q.pos.y * ppp);
            }
            let mut area = edge(v[0].pos, v[1].pos, v[2].pos);
            if area < 0.0 {
                v.swap(1, 2);
                area = -area;
            }
            if area < 1e-6 {
                continue;
            }
            let xs = v.map(|q| q.pos.x);
            let ys = v.map(|q| q.pos.y);
            let min = |a: [f32; 3]| a[0].min(a[1]).min(a[2]);
            let max = |a: [f32; 3]| a[0].max(a[1]).max(a[2]);
            // Top-left rule, so shared edges are drawn only once.
            let tl = |a: Pos2, b: Pos2| (a.y == b.y && b.x > a.x) || b.y < a.y;
            let inc = [tl(v[1].pos, v[2].pos), tl(v[2].pos, v[0].pos), tl(v[0].pos, v[1].pos)];
            for y in (min(ys).floor() as i32).max(cy0)..(max(ys).ceil() as i32).min(cy1) {
                for x in (min(xs).floor() as i32).max(cx0)..(max(xs).ceil() as i32).min(cx1) {
                    let q = pos2(x as f32 + 0.5, y as f32 + 0.5);
                    let e = [edge(v[1].pos, v[2].pos, q), edge(v[2].pos, v[0].pos, q), edge(v[0].pos, v[1].pos, q)];
                    if (0..3).any(|i| e[i] < 0.0 || (e[i] == 0.0 && !inc[i])) {
                        continue;
                    }
                    let k = e.map(|e| e / area);
                    let u = (0..3).map(|i| v[i].uv.x * k[i]).sum();
                    let vv = (0..3).map(|i| v[i].uv.y * k[i]).sum();
                    let tc = sample(tex, u, vv);
                    let cols = v.map(|q| q.color.to_array());
                    let s: [f32; 4] = std::array::from_fn(|j| tc[j] * (0..3).map(|i| cols[i][j] as f32 * k[i]).sum::<f32>() / 255.0);
                    let d = out.get_pixel_mut(x as u32, y as u32);
                    for j in 0..3 {
                        d[j] = (s[j] + d[j] as f32 * (1.0 - s[3] / 255.0)).round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
    }
    out
}

fn collect_text(s: &Shape, out: &mut Vec<(String, Rect)>) {
    match s {
        Shape::Text(t) => out.push((t.galley.text().to_string(), t.visual_bounding_rect())),
        Shape::Vec(v) => v.iter().for_each(|s| collect_text(s, out)),
        _ => {}
    }
}

fn raw_input(name: &str, id: ViewportId, size: Vec2) -> RawInput {
    W.with_borrow_mut(|w| {
        let mut info = ViewportInfo { native_pixels_per_point: Some(w.ppp), focused: Some(true), ..Default::default() };
        info.inner_rect = Some(Rect::from_min_size(pos2(50.0, 50.0), size));
        if w.close.as_deref() == Some(name) {
            w.close = None;
            info.events.push(egui::ViewportEvent::Close);
        }
        RawInput {
            viewport_id: id,
            viewports: [(id, info)].into_iter().collect(),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            max_texture_side: Some(8192),
            time: Some(w.time),
            events: w.events.remove(name).unwrap_or_default(),
            focused: true,
            ..Default::default()
        }
    })
}

fn finish(ctx: &egui::Context, name: &str, mut out: egui::FullOutput, size: Vec2) {
    W.with_borrow_mut(|w| apply_textures(w, &out.textures_delta));
    out.textures_delta.clear();
    let mut t = Vec::new();
    out.shapes.iter().for_each(|s| collect_text(&s.shape, &mut t));
    let ppp = out.pixels_per_point;
    let cap = W.with_borrow_mut(|w| {
        w.texts.insert(name.to_string(), t);
        w.seen.push(name.to_string());
        w.capture
    });
    if cap {
        let prims = ctx.tessellate(out.shapes, ppp);
        W.with_borrow_mut(|w| {
            let img = rasterise(w, prims, [(size.x * ppp) as u32, (size.y * ppp) as u32], ppp);
            w.shots.insert(name.to_string(), img);
        });
    }
}

struct Driver {
    ctx: egui::Context,
    app: App,
    size: Vec2,
}

impl Driver {
    fn new(prefs: Prefs, path: Option<PathBuf>, size: Vec2, ppp: f32) -> Self {
        W.with_borrow_mut(|w| *w = World { ppp, ..Default::default() });
        let ctx = egui::Context::default();
        crate::setup_style(&ctx);
        ctx.set_embed_viewports(false);
        egui::Context::set_immediate_viewport_renderer(|ctx, mut vp| {
            let name = vp.builder.title.clone().unwrap_or_default();
            let size = vp.builder.inner_size.unwrap_or(vec2(400.0, 300.0));
            let input = raw_input(&name, vp.ids.this, size);
            let out = ctx.run_ui(input, |ui| (vp.viewport_ui_cb)(ui));
            finish(ctx, &name, out, size);
        });
        let lang = crate::i18n::init(&prefs.language);
        let app = App::new(&ctx, prefs, lang, path, 1, false, false);
        let mut d = Driver { ctx, app, size };
        d.settle();
        d
    }

    fn step(&mut self) {
        W.with_borrow_mut(|w| {
            w.time += 1.0 / 60.0;
            w.texts.clear();
            w.seen.clear();
        });
        let input = raw_input(MAIN, ViewportId::ROOT, self.size);
        let app = &mut self.app;
        let out = self.ctx.run_ui(input, |ui| app.ui_main(ui));
        finish(&self.ctx, MAIN, out, self.size);
    }

    /// Run frames until background work (thumbnails, covers...) had time.
    fn settle(&mut self) {
        for _ in 0..12 {
            self.step();
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    fn send(&mut self, win: &str, e: Event) {
        W.with_borrow_mut(|w| w.events.entry(win.to_string()).or_default().push(e));
        self.step();
    }

    fn click_at(&mut self, win: &str, pos: Pos2, button: PointerButton) {
        self.send(win, Event::PointerMoved(pos));
        for pressed in [true, false] {
            self.send(win, Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE });
        }
        // Keep successive clicks from being merged into double clicks.
        W.with_borrow_mut(|w| w.time += 1.0);
        self.step();
        self.step();
    }

    fn drag(&mut self, win: &str, a: Pos2, b: Pos2) {
        let button = PointerButton::Primary;
        self.send(win, Event::PointerMoved(a));
        self.send(win, Event::PointerButton { pos: a, button, pressed: true, modifiers: Modifiers::NONE });
        for i in 1..=5 {
            self.send(win, Event::PointerMoved(a + (b - a) * (i as f32 / 5.0)));
        }
        self.send(win, Event::PointerButton { pos: b, button, pressed: false, modifiers: Modifiers::NONE });
        self.step();
    }

    fn find(&self, win: &str, text: &str) -> Pos2 {
        W.with_borrow(|w| {
            let t = w.texts.get(win).unwrap_or_else(|| panic!("no window '{win}', have {:?}", w.seen));
            t.iter().rev().find(|x| x.0 == text).unwrap_or_else(|| panic!("no text '{text}' in '{win}': {:?}", t.iter().map(|x| &x.0).collect::<Vec<_>>())).1.center()
        })
    }

    fn has(&self, win: &str, text: &str) -> bool {
        W.with_borrow(|w| w.texts.get(win).is_some_and(|t| t.iter().any(|x| x.0.contains(text))))
    }

    fn open(&self, win: &str) -> bool {
        W.with_borrow(|w| w.seen.iter().any(|s| s == win))
    }

    fn click(&mut self, win: &str, text: &str) {
        let p = self.find(win, text);
        self.click_at(win, p, PointerButton::Primary);
    }

    fn key(&mut self, win: &str, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.send(win, Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
        }
        self.step();
    }

    fn wheel(&mut self, pos: Pos2, dy: f32) {
        self.send(MAIN, Event::PointerMoved(pos));
        self.send(
            MAIN,
            Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, dy), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Modifiers::NONE },
        );
        self.step();
    }

    fn close(&mut self, win: &str) {
        W.with_borrow_mut(|w| w.close = Some(win.to_string()));
        self.step();
        self.step();
        assert!(!self.open(win), "'{win}' did not close");
    }

    fn act(&mut self, a: Act) {
        let ctx = self.ctx.clone();
        self.app.activate(&ctx, a);
        self.settle();
    }

    fn shot(&mut self, win: &str, file: &str) {
        W.with_borrow_mut(|w| w.capture = true);
        self.step();
        let img = W.with_borrow_mut(|w| {
            w.capture = false;
            w.shots.remove(win)
        });
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ui");
        std::fs::create_dir_all(&dir).unwrap();
        img.unwrap_or_else(|| panic!("no window '{win}'")).save(dir.join(format!("{file}.png"))).unwrap();
    }

    fn page(&self) -> usize {
        self.app.fh.get_current_page()
    }
}

/// A drawn "comic page": paper, black-framed colour panels, per-page hue.
fn comic_page(n: u32, w: u32, h: u32) -> Vec<u8> {
    let mut img = RgbaImage::from_pixel(w, h, Rgba([250, 247, 238, 255]));
    let cols = [[196, 70, 54], [62, 112, 160], [226, 178, 70], [90, 140, 84], [130, 92, 140]];
    let rows = 2 + n % 2;
    let g = 24;
    for r in 0..rows {
        let split = [w / 2, w / 3, w * 2 / 3][((r + n) % 3) as usize];
        for (i, (x0, x1)) in [(g, split - g / 2), (split + g / 2, w - g)].into_iter().enumerate() {
            let (y0, y1) = (g + r * (h - g) / rows, (r + 1) * (h - g) / rows);
            let c = cols[((n + r * 2 + i as u32) % 5) as usize];
            for y in y0..y1 {
                for x in x0..x1 {
                    let b = x - x0 < 5 || x1 - x <= 5 || y - y0 < 5 || y1 - y <= 5;
                    let (dx, dy) = (x as i64 - (x0 + x1) as i64 / 2, y as i64 - (y0 + y1) as i64 / 2);
                    let circle = dx * dx + dy * dy < ((x1 - x0).min(y1 - y0) as i64 / 3).pow(2);
                    let dots = !circle && (x / 6 + y / 6) % 2 == 0;
                    let k = if dots { 0.88 } else if circle { 1.15 } else { 1.0 };
                    let px = if b { [20, 20, 20] } else { c.map(|v: i32| (v as f32 * k).min(255.0) as u8) };
                    img.put_pixel(x, y, Rgba([px[0], px[1], px[2], 255]));
                }
            }
        }
    }
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img).to_rgb8().write_to(&mut out, image::ImageFormat::Jpeg).unwrap();
    out.into_inner()
}

fn make_comic(p: &Path, first: u32, pages: u32) {
    use std::io::Write;
    let mut z = zip::ZipWriter::new(std::fs::File::create(p).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    for i in 1..=pages {
        z.start_file(format!("pagina {i}.jpg"), o).unwrap();
        z.write_all(&comic_page(first + i, 620, 900)).unwrap();
    }
    z.start_file("leeme.txt", o).unwrap();
    z.write_all("Escaneado para pruebas.\nÑandú, café, corazón.".as_bytes()).unwrap();
    z.finish().unwrap();
}

/// Keep the user's real preferences, library and thumbnails out of it.
fn sandbox() -> tempfile::TempDir {
    static DATA: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        let d = tempfile::tempdir().unwrap();
        // Set once, before any UI test reads them.
        unsafe {
            std::env::set_var("COMIX_CONFIG_DIR", d.path().join("config"));
            std::env::set_var("COMIX_DATA_DIR", d.path().join("data"));
        }
        d
    });
    assert!(crate::prefs::config_dir().starts_with(std::env::temp_dir()) || std::env::var_os("COMIX_CONFIG_DIR").is_some());
    tempfile::tempdir().unwrap()
}

fn es() -> Prefs {
    // The library is shared by the tests running at the same time: opening
    // a book must not add it to "Recent" there (tested on its own).
    // COMIX_SHOT_LANG=en takes the README captures in English.
    let language = std::env::var("COMIX_SHOT_LANG").unwrap_or_else(|_| "es".into());
    Prefs { language, auto_add_to_recent: false, ..Default::default() }
}

#[test]
fn ui_viewer() {
    let dir = sandbox();
    let c = dir.path().join("Aventura 1.cbz");
    make_comic(&c, 0, 6);
    let mut d = Driver::new(es(), Some(c), vec2(760.0, 820.0), 1.0);
    assert!(d.app.fh.file_loaded);
    d.shot(MAIN, "01-principal");
    let mid = pos2(430.0, 400.0);
    d.key(MAIN, Key::PageDown, Modifiers::NONE);
    assert_eq!(d.page(), 2);
    d.click_at(MAIN, mid, PointerButton::Primary);
    assert_eq!(d.page(), 3, "click = next page");
    d.wheel(mid, 1.0);
    assert_eq!(d.page(), 2, "wheel up in best fit = previous page");
    d.act(Act::DoublePage);
    d.shot(MAIN, "02-doble-pagina");
    assert!(d.app.right_tex.is_some());
    d.key(MAIN, Key::End, Modifiers::NONE);
    assert_eq!(d.page(), 5);
    d.act(Act::DoublePage);
    d.act(Act::FitWidth);
    d.key(MAIN, Key::Home, Modifiers::NONE);
    d.wheel(mid, -1.0);
    assert!(d.app.vval > 0.0, "wheel scrolls in fit-width");
    d.shot(MAIN, "03-ajustar-ancho");
    d.drag(MAIN, mid, mid - vec2(0.0, 120.0));
    assert!(d.app.vval > 100.0 && d.page() == 1, "dragging pans and does not flip");
    d.act(Act::Lens);
    d.send(MAIN, Event::PointerMoved(mid));
    d.shot(MAIN, "04-lupa");
    d.act(Act::Lens);
    d.click_at(MAIN, mid, PointerButton::Secondary);
    d.shot(MAIN, "05-menu-contextual");
    d.key(MAIN, Key::Escape, Modifiers::NONE);
    for i in 0..d.app.menu_titles().len() {
        let t = d.app.menu_titles()[i].clone();
        d.click(MAIN, &t);
        assert!(d.app.open_menu.is_some(), "menu {t}");
        d.shot(MAIN, &format!("06-menu-{i}"));
        d.key(MAIN, Key::Escape, Modifiers::NONE);
        assert!(d.app.open_menu.is_none(), "Escape closes menu {t}");
    }
    d.act(Act::BestFit);
    d.act(Act::Rotate90);
    d.shot(MAIN, "07-rotada");
}

#[test]
fn ui_dialogs() {
    let dir = sandbox();
    let c = dir.path().join("Aventura 1.cbz");
    make_comic(&c, 0, 5);
    let mut d = Driver::new(es(), Some(c), vec2(760.0, 820.0), 1.0);
    let t = crate::i18n::tr;
    let (prefs, props, comments, enh, edit, bm, about, maint) =
        (t("Preferences"), t("Properties"), t("Comments"), t("Enhance image"), t("Edit archive"), t("Edit bookmarks"), t("About"), t("Thumbnail maintenance"));
    let closebtn = crate::i18n::trm("_Close");

    d.act(Act::Preferences);
    d.shot(&prefs, "10-preferencias-1");
    assert!(d.app.prefs.show_page_numbers_on_thumbnails);
    d.click(&prefs, &t("Show page numbers on thumbnails."));
    assert!(!d.app.prefs.show_page_numbers_on_thumbnails);
    d.click(&prefs, &t("Behaviour"));
    d.shot(&prefs, "11-preferencias-2");
    d.click(&prefs, &t("Display"));
    d.shot(&prefs, "12-preferencias-3");
    d.click(&prefs, &t("Best fit mode"));
    d.shot(&prefs, "13-combo");
    d.click(&prefs, &t("Fit width mode"));
    assert_eq!(d.app.prefs.default_zoom_mode, 1);
    d.click(&prefs, &closebtn);
    assert!(!d.open(&prefs));
    assert_eq!(Prefs::load().default_zoom_mode, 1, "saved on close");

    d.act(Act::Properties);
    d.shot(&props, "14-propiedades-archivo");
    d.click(&props, &t("Image"));
    d.shot(&props, "15-propiedades-imagen");
    d.close(&props);

    d.act(Act::Comments);
    assert!(d.has(&comments, "Ñandú"));
    d.shot(&comments, "16-comentarios");
    d.key(&comments, Key::Escape, Modifiers::NONE);
    assert!(!d.open(&comments), "Escape closes dialogs");

    d.act(Act::EnhanceImage);
    d.click(&enh, &t("Automatically adjust contrast."));
    assert!(d.app.enhancer.autocontrast);
    d.shot(&enh, "17-mejorar");
    d.click(&enh, &t("Defaults"));
    assert!(!d.app.enhancer.autocontrast);
    d.close(&enh);

    d.act(Act::EditArchive);
    d.shot(&edit, "18-editar-archivo");
    d.click(&edit, &t("Other files"));
    assert!(d.has(&edit, "leeme.txt"));
    d.shot(&edit, "19-otros-archivos");
    d.close(&edit);

    d.act(Act::AddBookmark);
    d.key(MAIN, Key::PageDown, Modifiers::NONE);
    d.act(Act::AddBookmark);
    let n = d.app.bookmarks.bookmarks.len();
    d.act(Act::EditBookmarks);
    d.shot(&bm, "20-marcadores");
    d.close(&bm);
    assert_eq!(d.app.bookmarks.bookmarks.len(), n);
    d.act(Act::ClearBookmarks);
    d.shot("Comix", "21-confirmar");
    d.click("Comix", &t("No"));
    assert_eq!(d.app.bookmarks.bookmarks.len(), n);
    d.act(Act::ClearBookmarks);
    d.click("Comix", &t("Yes"));
    assert!(d.app.bookmarks.bookmarks.is_empty());

    d.act(Act::About);
    d.shot(&about, "22-acerca");
    d.click(&about, &t("Credits"));
    assert!(d.has(&about, "Sebastian Sotomontes") && d.has(&about, "Pontus Ekberg"));
    d.shot(&about, "23-creditos");
    d.close(&about);

    d.act(Act::ThumbnailMaintenance);
    d.shot(&maint, "24-mantenimiento");
    d.click(&maint, &t("Cleanup"));
    d.settle();
    d.close(&maint);
}

#[test]
fn ui_library() {
    let dir = sandbox();
    let mut books = Vec::new();
    for i in 1..=7 {
        let p = dir.path().join(format!("Tomo {i}.cbz"));
        make_comic(&p, i * 2, 2);
        books.push(p);
    }
    let mut d = Driver::new(es(), None, vec2(700.0, 500.0), 1.0);
    d.shot(MAIN, "30-vacia");
    let t = crate::i18n::tr;
    let lib = t("Library");
    d.act(Act::Library);
    d.app.library.as_mut().unwrap().add_books(books, None);
    for _ in 0..15 {
        d.settle();
        if !d.app.library.as_ref().unwrap().modal_open() {
            break;
        }
    }
    d.settle();
    d.settle();
    d.click(&lib, &t("Add collection"));
    d.shot("Comix", "31-nueva-coleccion");
    d.key("Comix", Key::A, Modifiers::COMMAND);
    d.send("Comix", Event::Text("Mangas".into()));
    d.click("Comix", &t("OK"));
    assert!(d.has(&lib, "Mangas"), "collection was created");
    d.click(&lib, &t("All books"));
    d.settle();
    let first = pos2(217.0 + 50.0, 70.0);
    d.click_at(&lib, first, PointerButton::Primary);
    assert!(d.has(&lib, "Tomo "), "info box shows the selected book");
    d.shot(&lib, "32-biblioteca");
    let dest = d.find(&lib, "Mangas");
    d.drag(&lib, first, dest);
    d.click(&lib, "Mangas");
    d.settle();
    d.click_at(&lib, first, PointerButton::Primary);
    assert!(d.has(&lib, "Tomo "), "dropped book is in the collection");
    d.click_at(&lib, first, PointerButton::Secondary);
    d.shot(&lib, "33-biblioteca-menu");
    d.key(&lib, Key::Escape, Modifiers::NONE);
    assert!(d.open(&lib), "Escape only closes the menu");
    d.click(&lib, &t("Open"));
    d.settle();
    assert!(d.app.fh.file_loaded && d.app.library.is_none(), "Open loads the book");
}

/// What was added in 5.1, through the interface.
#[test]
fn ui_new_features() {
    use std::io::Write;
    let dir = sandbox();
    let t = crate::i18n::tr;
    let tm = crate::i18n::trm;
    let a = dir.path().join("Serie").join("Tomo 1.cbz");
    std::fs::create_dir_all(a.parent().unwrap()).unwrap();
    make_comic(&a, 0, 12);
    make_comic(&dir.path().join("Serie").join("Tomo 2.cbz"), 20, 3);
    let mut d = Driver::new(es(), Some(a.clone()), vec2(760.0, 820.0), 1.0);
    assert!(d.app.fh.file_loaded);

    // Go menu with the new entries, and skipping ten pages.
    d.click(MAIN, &tm("_Go"));
    assert!(d.has(MAIN, &t("Forward ten pages")) && d.has(MAIN, &t("Next directory")));
    d.shot(MAIN, "50-menu-ir");
    d.key(MAIN, Key::Escape, Modifiers::NONE);
    d.click(MAIN, &tm("_File"));
    assert!(d.has(MAIN, &tm("Open _with")));
    d.shot(MAIN, "50a-menu-archivo");
    d.key(MAIN, Key::Escape, Modifiers::NONE);
    d.click(MAIN, &tm("_View"));
    d.shot(MAIN, "50b-menu-ver");
    d.key(MAIN, Key::Escape, Modifiers::NONE);
    d.key(MAIN, Key::PageDown, Modifiers::SHIFT);
    assert_eq!(d.page(), 11);
    d.key(MAIN, Key::PageUp, Modifiers::SHIFT);
    assert_eq!(d.page(), 1);
    d.key(MAIN, Key::N, Modifiers::COMMAND);
    d.settle();
    assert!(d.app.fh.get_pretty_current_filename().contains("Tomo 2"), "Ctrl+N opens the next archive");
    d.key(MAIN, Key::P, Modifiers::COMMAND);
    d.settle();
    assert!(d.app.fh.get_pretty_current_filename().contains("Tomo 1"));

    // Reading position: leave Tomo 1 at page 5, open Tomo 2, come back.
    d.app.set_page(5);
    d.settle();
    let b = dir.path().join("Serie").join("Tomo 2.cbz");
    d.app.open_file(&b, 1);
    d.app.open_file(&a, 1);
    d.settle();
    assert_eq!(d.page(), 5, "continues where it was left");
    assert!(d.has(MAIN, &super::fmt1("Continuing at page %d.", &5)), "and says so");

    // Ctrl+wheel zooms from best fit (switching to manual zoom).
    let mid = pos2(380.0, 400.0);
    d.send(MAIN, Event::PointerMoved(mid));
    d.send(MAIN, Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, 1.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Modifiers::COMMAND });
    d.settle();
    assert_eq!(d.app.zoom_mode, crate::prefs::ZOOM_MODE_MANUAL);
    assert!(d.app.manual_zoom > 50.0 && d.app.manual_zoom < 200.0, "{}", d.app.manual_zoom);
    d.act(Act::BestFit);

    // Page information (Tab) and statusbar fields (right click).
    d.key(MAIN, Key::Tab, Modifiers::NONE);
    assert!(d.has(MAIN, "Tomo 1.cbz"));
    d.shot(MAIN, "51-osd");
    let sb = pos2(300.0, 820.0 - 10.0);
    d.click_at(MAIN, sb, PointerButton::Secondary);
    assert!(d.has(MAIN, &t("File size")));
    d.shot(MAIN, "52-barra-de-estado");
    d.click(MAIN, &t("Path"));
    assert!(d.app.prefs.statusbar_fields & crate::prefs::STATUS_PATH != 0);
    assert!(d.has(MAIN, &dir.path().join("Serie").display().to_string()) || d.has(MAIN, "Serie"));

    // Fit to size, double page with the cover alone and a wide gap.
    d.app.prefs.fit_to_size_height = 400;
    d.act(Act::FitSize);
    assert_eq!(d.app.zoom_mode, crate::prefs::ZOOM_MODE_SIZE);
    d.shot(MAIN, "53-tamano-fijo");
    d.act(Act::BestFit);
    d.app.prefs.show_first_page_alone = true;
    d.app.prefs.space_between_two_pages = 24;
    d.act(Act::FirstPage);
    d.act(Act::DoublePage);
    assert!(!d.app.displayed_double(), "the cover is alone");
    d.act(Act::NextPage);
    assert!(d.app.displayed_double());
    d.shot(MAIN, "54-doble-pagina-espacio");
    d.act(Act::DoublePage);

    // Invert colours.
    let before = d.app.left_image.as_ref().unwrap().get_pixel(3, 3).0;
    d.act(Act::InvertColors);
    let after = d.app.left_image.as_ref().unwrap().get_pixel(3, 3).0;
    assert_eq!(after[0], 255 - before[0]);
    d.shot(MAIN, "55-invertido");
    d.act(Act::InvertColors);

    // Preferences: the new tabs.
    let prefs = t("Preferences");
    d.act(Act::Preferences);
    d.shot(&prefs, "56a-prefs-apariencia");
    d.click(&prefs, &t("Display"));
    d.shot(&prefs, "56b-prefs-visor");
    d.click(&prefs, &t("Behaviour"));
    d.shot(&prefs, "56-prefs-comportamiento");
    d.click(&prefs, &t("Shortcuts"));
    d.shot(&prefs, "57-prefs-atajos");
    // Give "Next page" the key J.
    d.click(&prefs, &t("Next page").replace('_', ""));
    d.click(&prefs, &t("Change..."));
    assert!(d.has(&prefs, &t("Press a key...")));
    d.key(&prefs, Key::J, Modifiers::NONE);
    assert_eq!(d.app.keymap.lookup(Key::J, Modifiers::NONE), Some(Act::NextPage));
    d.click(&prefs, &t("Open with"));
    d.click(&prefs, &t("Add command"));
    d.shot(&prefs, "58-prefs-abrir-con");
    assert_eq!(d.app.prefs.openwith_commands.len(), 1);
    d.close(&prefs);
    let p = d.page();
    d.key(MAIN, Key::J, Modifiers::NONE);
    assert_eq!(d.page(), p + 1, "the new key works");

    // Animated GIF in a folder of images.
    let gifs = dir.path().join("gifs");
    std::fs::create_dir_all(&gifs).unwrap();
    let mut out = Vec::new();
    {
        let mut e = image::codecs::gif::GifEncoder::new(&mut out);
        for v in [30u8, 220] {
            let f = image::Frame::from_parts(RgbaImage::from_pixel(60, 60, Rgba([v, v, v, 255])), 0, 0, image::Delay::from_numer_denom_ms(80, 1));
            e.encode_frame(f).unwrap();
        }
    }
    std::fs::File::create(gifs.join("anim.gif")).unwrap().write_all(&out).unwrap();
    d.app.open_file(&gifs.join("anim.gif"), 1);
    d.settle();
    let f0 = d.app.left_image.as_ref().unwrap().get_pixel(30, 30)[0];
    let mut changed = false;
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(20));
        d.step();
        if d.app.left_image.as_ref().unwrap().get_pixel(30, 30)[0] != f0 {
            changed = true;
            break;
        }
    }
    assert!(changed, "the animation plays");

    // Password prompt.
    let sec = dir.path().join("Secreto.cbz");
    {
        let mut z = zip::ZipWriter::new(std::fs::File::create(&sec).unwrap());
        let o = zip::write::SimpleFileOptions::default().with_aes_encryption(zip::AesMode::Aes256, "clave");
        z.start_file("p1.jpg", o).unwrap();
        z.write_all(&comic_page(3, 620, 900)).unwrap();
        z.finish().unwrap();
    }
    d.app.open_file(&sec, 1);
    d.settle();
    assert!(!d.app.fh.file_loaded);
    assert!(d.has("Comix", &t("Enter the password")));
    d.send("Comix", Event::Text("clave".into()));
    assert!(!d.has("Comix", "clave"), "the password is hidden");
    d.shot("Comix", "59-contrasena");
    d.click("Comix", &t("OK"));
    d.settle();
    assert!(d.app.fh.file_loaded, "opens with the password");

    // Library: sort and watched folders.
    let lib = t("Library");
    d.act(Act::Library);
    d.settle();
    assert!(d.has(&lib, &t("Sort by")));
    d.click(&lib, &t("Watched folders..."));
    assert!(d.has(&t("Watched folders"), &t("Scan now")));
    d.shot(&t("Watched folders"), "60-carpetas-vigiladas");
    d.close(&t("Watched folders"));
    d.shot(&lib, "61-biblioteca-orden");
}

#[test]
fn ui_hidpi() {
    let dir = sandbox();
    let c = dir.path().join("Aventura 1.cbz");
    make_comic(&c, 0, 3);
    let mut d = Driver::new(es(), Some(c), vec2(640.0, 620.0), 1.5);
    assert_eq!(d.ctx.pixels_per_point(), 1.5);
    d.act(Act::FitManual);
    d.shot(MAIN, "40-hidpi");
}

/// Captures for the README (COMIX_DEMO = folder with .cbz files).
#[test]
#[ignore]
fn readme_shots() {
    let _s = sandbox();
    let mut books: Vec<PathBuf> = std::fs::read_dir(std::env::var("COMIX_DEMO").unwrap()).unwrap().map(|e| e.unwrap().path()).collect();
    books.sort();
    let t = crate::i18n::tr;
    let mut d = Driver::new(es(), Some(books[0].clone()), vec2(860.0, 900.0), 1.0);
    d.settle();
    d.settle();
    d.shot(MAIN, "r-visor");
    let ver = d.app.menu_titles()[2].clone();
    d.click(MAIN, &ver);
    d.shot(MAIN, "r-menu");
    d.key(MAIN, Key::Escape, Modifiers::NONE);
    d.act(Act::FitWidth);
    d.act(Act::Lens);
    d.send(MAIN, Event::PointerMoved(pos2(520.0, 470.0)));
    d.shot(MAIN, "r-lupa");
    d.act(Act::Lens);
    d.act(Act::EnhanceImage);
    d.shot(&t("Enhance image"), "r-mejorar");
    d.close(&t("Enhance image"));
    d.act(Act::Preferences);
    d.shot(&t("Preferences"), "r-preferencias");
    d.close(&t("Preferences"));
    d.act(Act::EditArchive);
    for _ in 0..8 {
        d.settle();
    }
    d.shot(&t("Edit archive"), "r-editar");
    d.close(&t("Edit archive"));
    d.act(Act::Library);
    d.app.library.as_mut().unwrap().add_books(books.clone(), None);
    for _ in 0..40 {
        d.settle();
    }
    let lib = t("Library");
    d.click_at(&lib, pos2(267.0, 70.0), PointerButton::Primary);
    d.shot(&lib, "r-biblioteca");
    let mut d = Driver::new(es(), Some(books[0].clone()), vec2(1200.0, 820.0), 1.0);
    d.act(Act::DoublePage);
    d.settle();
    d.settle();
    d.shot(MAIN, "r-doble");
}

/// Captures of what 5.1 added, for the web page (COMIX_DEMO as above).
#[test]
#[ignore]
fn web_shots() {
    let _s = sandbox();
    let mut books: Vec<PathBuf> = std::fs::read_dir(std::env::var("COMIX_DEMO").unwrap()).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "cbz")).collect();
    books.sort();
    let t = crate::i18n::tr;
    let mut d = Driver::new(es(), Some(books[0].clone()), vec2(860.0, 900.0), 1.0);
    d.settle();
    d.settle();
    d.key(MAIN, Key::Tab, Modifiers::NONE);
    d.shot(MAIN, "w-datos");
    d.act(Act::Osd);
    d.settle();
    let ir = d.app.menu_titles()[3].clone();
    d.click(MAIN, &ir);
    d.shot(MAIN, "w-ir");
    d.key(MAIN, Key::Escape, Modifiers::NONE);
    d.act(Act::InvertColors);
    d.settle();
    d.shot(MAIN, "w-invertido");
    d.act(Act::InvertColors);
    d.act(Act::Preferences);
    let prefs = t("Preferences");
    d.click(&prefs, &t("Shortcuts"));
    d.shot(&prefs, "w-atajos");
    d.click(&prefs, &t("Open with"));
    d.click(&prefs, &t("Add command"));
    d.shot(&prefs, "w-abrir-con");
    d.click(&prefs, &t("Behaviour"));
    d.shot(&prefs, "w-comportamiento");
    d.close(&prefs);
    d.app.prefs.library_cover_size = 128;
    d.app.prefs.lib_window_width = 860.0;
    d.app.prefs.lib_window_height = 480.0;
    d.act(Act::Library);
    d.app.library.as_mut().unwrap().add_books(books.clone(), None);
    for _ in 0..40 {
        d.settle();
    }
    let lib = t("Library");
    d.click_at(&lib, pos2(330.0, 120.0), PointerButton::Primary);
    d.settle();
    d.shot(&lib, "w-biblioteca");
}
/// A book of tall pages (a webtoon) with a ComicInfo.xml.
fn make_webtoon(p: &Path, first: u32, pages: u32, info: bool) {
    use std::io::Write;
    let mut z = zip::ZipWriter::new(std::fs::File::create(p).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    for i in 1..=pages {
        z.start_file(format!("{i:03}.jpg"), o).unwrap();
        z.write_all(&comic_page(first + i, 600, 1800)).unwrap();
    }
    if info {
        z.start_file("ComicInfo.xml", o).unwrap();
        z.write_all("<?xml version=\"1.0\"?><ComicInfo><Series>Nemo en la nube</Series><Number>1</Number><Title>El primer sueño</Title><Writer>Sebastian Sotomontes</Writer><Year>2026</Year><Month>12</Month><Summary>Una tira larga para probar la lectura continua: las páginas van una debajo de otra, sin cortes.</Summary></ComicInfo>".as_bytes()).unwrap();
    }
    z.finish().unwrap();
}

#[test]
fn ui_52_features() {
    use std::io::Write;
    let dir = sandbox();
    let t = crate::i18n::tr;
    let tm = crate::i18n::trm;
    let a = dir.path().join("Webtoon").join("Tomo A.cbz");
    std::fs::create_dir_all(a.parent().unwrap()).unwrap();
    make_webtoon(&a, 0, 5, true);
    make_webtoon(&dir.path().join("Webtoon").join("Tomo B.cbz"), 10, 2, false);
    let size = vec2(900.0, 760.0);
    let mut d = Driver::new(es(), Some(a.clone()), size, 1.0);
    assert!(d.app.fh.file_loaded);
    let mid = pos2(500.0, 400.0);

    // Continuous mode: the pages one below the other.
    d.click(MAIN, &tm("_View"));
    assert!(d.has(MAIN, &tm("_Continuous mode (webtoon)")));
    d.key(MAIN, Key::Escape, Modifiers::NONE);
    d.key(MAIN, Key::V, Modifiers::NONE);
    assert!(d.app.is_continuous, "V switches continuous mode on");
    d.settle();
    assert_eq!(d.app.cont_built_height(0), Some(1800.0), "a narrow page keeps its size");
    assert!(d.has(MAIN, "600x1800 (100.0%)"), "the statusbar shows the size of the page");
    // 6 x 3 steps of a fifth of the view (135 px): into the second page.
    for _ in 0..6 {
        d.wheel(mid, -3.0);
    }
    d.settle();
    assert_eq!(d.page(), 2, "scrolling went down to the second page");
    assert!(d.app.cont.off > 0.0);
    d.shot(MAIN, "70-continuo");
    // Arrows and Home/End.
    let before = (d.page(), d.app.cont.off);
    d.key(MAIN, Key::ArrowDown, Modifiers::NONE);
    let after = (d.page(), d.app.cont.off);
    assert!(after.0 > before.0 || after.1 > before.1, "arrow down: {before:?} -> {after:?}");
    d.act(Act::LastPage);
    assert_eq!(d.page(), 5);
    // At the end, Space goes on with the next book.
    for _ in 0..12 {
        if d.app.fh.get_pretty_current_filename().contains("Tomo B") {
            break;
        }
        d.key(MAIN, Key::Space, Modifiers::NONE);
        d.settle();
    }
    assert!(d.app.fh.get_pretty_current_filename().contains("Tomo B"), "Space past the end opens the next book");
    assert_eq!(d.page(), 1);
    d.app.open_file_at(&a, 1);
    d.settle();
    // Bigger window: the view is kept, the page stays the same.
    d.act(Act::Continuous);
    assert!(!d.app.is_continuous);

    // Go to page, with its preview.
    d.act(Act::GoToPage);
    let gt = t("Go to page");
    assert!(d.has(&gt, &super::fmt1("of %d", &5)));
    d.app.dialogs.set_goto_page(4.0);
    d.settle();
    d.shot(&gt, "71-ir-a-pagina");
    d.click(&gt, &t("Go"));
    d.settle();
    assert_eq!(d.page(), 4);
    assert!(!d.open(&gt));

    // Random page: another page every time.
    for _ in 0..5 {
        let p = d.page();
        d.act(Act::RandomPage);
        assert_ne!(d.page(), p);
    }

    // Mouse buttons back/forward.
    d.act(Act::FirstPage);
    d.click_at(MAIN, mid, PointerButton::Extra2);
    assert_eq!(d.page(), 2, "forward button");
    d.click_at(MAIN, mid, PointerButton::Extra1);
    assert_eq!(d.page(), 1, "back button");

    // Double click: fullscreen, without turning the page.
    d.send(MAIN, Event::PointerMoved(mid));
    for _ in 0..2 {
        for pressed in [true, false] {
            d.send(MAIN, Event::PointerButton { pos: mid, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        }
    }
    d.settle();
    assert!(d.app.is_fullscreen, "double click enters fullscreen");
    assert_eq!(d.page(), 1, "and does not turn the page");
    d.key(MAIN, Key::Escape, Modifiers::NONE);
    assert!(!d.app.is_fullscreen);
    // A single click still turns the page (a moment later).
    d.click_at(MAIN, mid, PointerButton::Primary);
    d.settle();
    assert_eq!(d.page(), 2, "single click");

    // Touch: a swipe to the left shows the next page.
    let touch = |phase, pos| Event::Touch { device_id: egui::TouchDeviceId(1), id: egui::TouchId(7), phase, pos, force: None };
    d.send(MAIN, touch(egui::TouchPhase::Start, pos2(700.0, 400.0)));
    d.send(MAIN, touch(egui::TouchPhase::Move, pos2(450.0, 405.0)));
    d.send(MAIN, touch(egui::TouchPhase::End, pos2(200.0, 410.0)));
    d.settle();
    assert_eq!(d.page(), 3, "swipe left");
    d.send(MAIN, touch(egui::TouchPhase::Start, pos2(200.0, 400.0)));
    d.send(MAIN, touch(egui::TouchPhase::End, pos2(700.0, 400.0)));
    d.settle();
    assert_eq!(d.page(), 2, "swipe right");

    // Bookmark with a note.
    d.act(Act::AddBookmark);
    d.act(Act::EditBookmarks);
    let eb = t("Edit bookmarks");
    d.click(&eb, "Tomo A.cbz");
    let note = d.find(&eb, &format!("{}:", t("Note")));
    d.click_at(&eb, note + vec2(120.0, 0.0), PointerButton::Primary);
    d.send(&eb, Event::Text("Aquí vuela Nemo".into()));
    d.shot(&eb, "72-marcadores-nota");
    d.click(&eb, &tm("_Close"));
    d.settle();
    assert_eq!(d.app.bookmarks.bookmarks[0].note, "Aquí vuela Nemo");
    d.click(MAIN, &tm("_Bookmarks"));
    assert!(d.has(MAIN, "Aquí vuela Nemo"), "the note shows in the menu");
    d.key(MAIN, Key::Escape, Modifiers::NONE);

    // Properties: the ComicInfo of the book.
    d.act(Act::Properties);
    let pr = t("Properties");
    d.click(&pr, &t("Comic"));
    assert!(d.has(&pr, "Nemo en la nube #1"));
    assert!(d.has(&pr, &t("Writer")) && d.has(&pr, "2026-12"));
    d.shot(&pr, "73-propiedades-comic");
    d.close(&pr);

    // Remember the password of an encrypted book.
    let sec = dir.path().join("Secreto 52.cbz");
    {
        let mut z = zip::ZipWriter::new(std::fs::File::create(&sec).unwrap());
        let o = zip::write::SimpleFileOptions::default().with_aes_encryption(zip::AesMode::Aes256, "nube");
        z.start_file("p1.jpg", o).unwrap();
        z.write_all(&comic_page(3, 620, 900)).unwrap();
        z.finish().unwrap();
    }
    d.app.open_file(&sec, 1);
    d.settle();
    assert!(d.has("Comix", &t("Remember the password")));
    d.send("Comix", Event::Text("nube".into()));
    d.click("Comix", &t("Remember the password"));
    d.shot("Comix", "74-recordar-contrasena");
    d.click("Comix", &t("OK"));
    d.settle();
    assert!(d.app.fh.file_loaded);
    assert_eq!(crate::secrets::recall(&sec).as_deref(), Some("nube"), "kept for the next time");
    crate::secrets::forget(&sec);

    // A page bigger than a texture is shown at 100 % in tiles.
    let big = dir.path().join("panorama.png");
    let mut img = RgbaImage::from_pixel(9000, 300, Rgba([200, 200, 200, 255]));
    for x in 0..9000 {
        img.put_pixel(x, 150, Rgba([(x % 256) as u8, 0, 0, 255]));
    }
    img.save(&big).unwrap();
    d.app.open_file(&big, 1);
    d.act(Act::ZoomOriginal);
    assert_eq!(d.app.left_size.x, 9000.0, "not reduced to the texture limit");
    assert!(d.app.left_tex.as_ref().unwrap().tile_count() >= 2);

    // The new preferences.
    let prefs = t("Preferences");
    d.act(Act::Preferences);
    d.click(&prefs, &t("Behaviour"));
    assert!(d.has(&prefs, &t("Quit Comix with the Escape key.")), "the whole tab fits");
    d.shot(&prefs, "75-prefs-comportamiento-52");
    d.click(&prefs, &t("Display"));
    assert!(d.has(&prefs, &t("Use continuous mode by default.")));
    d.shot(&prefs, "76-prefs-visor-52");
    d.click(&prefs, &t("Advanced"));
    assert!(d.has(&prefs, &t("Open files in the Comix window already open.")) && d.has(&prefs, &t("Use the colour profiles of the images.")));
    d.shot(&prefs, "77-prefs-avanzado");
    d.close(&prefs);
}

/// Captures of every built-in theme (COMIX_DEMO = folder with .cbz files):
/// target/ui/tema-<id>-*.png.
#[test]
#[ignore]
fn theme_shots() {
    let _s = sandbox();
    let mut books: Vec<PathBuf> = std::fs::read_dir(std::env::var("COMIX_DEMO").unwrap()).unwrap().map(|e| e.unwrap().path()).collect();
    books.sort();
    let t = crate::i18n::tr;
    for th in crate::theme::builtins() {
        let mut p = es();
        p.theme = th.id.clone();
        let v = th.look.viewer_bg;
        p.bg_colour = (v.r() as u16 * 257, v.g() as u16 * 257, v.b() as u16 * 257);
        let mut d = Driver::new(p, Some(books[0].clone()), vec2(900.0, 720.0), 1.0);
        d.settle();
        d.settle();
        d.shot(MAIN, &format!("tema-{}-visor", th.id));
        let ver = d.app.menu_titles()[2].clone();
        d.click(MAIN, &ver);
        d.shot(MAIN, &format!("tema-{}-menu", th.id));
        d.key(MAIN, Key::Escape, Modifiers::NONE);
        d.act(Act::Preferences);
        d.shot(&t("Preferences"), &format!("tema-{}-prefs", th.id));
        d.click(&t("Preferences"), &t("Behaviour"));
        d.shot(&t("Preferences"), &format!("tema-{}-prefs2", th.id));
        d.close(&t("Preferences"));
        d.act(Act::Properties);
        for _ in 0..4 {
            d.settle();
        }
        d.shot(&t("Properties"), &format!("tema-{}-propiedades", th.id));
        d.close(&t("Properties"));
        // A message, and a word in the statusbar.
        d.app.dialogs.msg = Some(crate::dialogs::Msg::new(
            "dialog-warning",
            "No se pudo abrir el archivo".into(),
            "El archivo está dañado o no es un cómic. Prueba con otro.".into(),
            crate::dialogs::Buttons::Close,
            crate::dialogs::MainMsg::Info,
        ));
        d.settle();
        d.shot("Comix", &format!("tema-{}-mensaje", th.id));
        d.app.dialogs.msg = None;
        d.app.set_message("Página 2 de 4".into());
        d.act(Act::NextPage);
        d.settle();
        d.app.set_message("Abierto: Little Nemo - El huerto.cbz".into());
        d.settle();
        d.shot(MAIN, &format!("tema-{}-aviso", th.id));
    }
}
/// Themes and skins (5.3): choosing a theme, the skin editor seen live,
/// saving and cancelling, the icons of each theme and the comic pieces.
#[test]
fn ui_themes_and_skins() {
    let dir = sandbox();
    let t = crate::i18n::tr;
    let a = dir.path().join("Temas").join("Tomo.cbz");
    std::fs::create_dir_all(a.parent().unwrap()).unwrap();
    make_comic(&a, 0, 4);
    let mut d = Driver::new(es(), Some(a.clone()), vec2(900.0, 720.0), 1.0);
    d.settle();
    assert_eq!(crate::theme::current().id, "clearlooks");
    assert!(d.app.icons.key.starts_with("tango"));
    // Preferences > Appearance > Theme.
    d.act(Act::Preferences);
    let prefs = t("Preferences");
    assert!(d.has(&prefs, &t("Theme")));
    d.shot(&prefs, "79-prefs-tema");
    d.click(&prefs, "Clearlooks");
    d.click(&prefs, "Viñeta");
    d.settle();
    assert_eq!(d.app.prefs.theme, "vineta");
    assert_eq!(crate::theme::current().id, "vineta");
    assert_eq!(d.app.prefs.bg_rgb8(), [0x2E, 0x8F, 0xC9], "the theme brings its background");
    d.settle();
    assert!(d.app.icons.key.starts_with("vineta"), "comic icons: {}", d.app.icons.key);
    d.shot(&prefs, "80-prefs-tema-vineta");
    // A skin made from it: every change is seen at once.
    d.click(&prefs, &t("Create skin..."));
    d.settle();
    assert!(d.app.dialogs.skin_editor_open());
    let ed = t("Skin editor");
    d.shot(&ed, "81-editor-pieles");
    {
        let s = d.app.dialogs.skin_mut().unwrap();
        assert_eq!(s.name, format!("Viñeta ({})", t("mine")));
        s.name = "Prueba UI".into();
        s.look.accent = Color32::from_rgb(0x10, 0x80, 0x30);
        s.look.shadow = 5.0;
    }
    d.settle();
    assert_eq!(crate::theme::look().accent, Color32::from_rgb(0x10, 0x80, 0x30), "seen live");
    d.click(&ed, &t("Save skin"));
    d.settle();
    assert!(!d.app.dialogs.skin_editor_open());
    assert_eq!(d.app.prefs.theme, "skin:Prueba UI");
    let file = crate::theme::skins_dir().join("Prueba UI.comixskin");
    assert!(file.is_file());
    assert_eq!(crate::theme::load_skin(&file).unwrap().look.shadow, 5.0);
    // Edit it again and cancel: nothing changes.
    d.click(&prefs, &t("Edit skin..."));
    d.settle();
    d.app.dialogs.skin_mut().unwrap().look.bg = Color32::from_rgb(1, 2, 3);
    d.settle();
    assert_eq!(crate::theme::look().bg, Color32::from_rgb(1, 2, 3));
    d.click(&ed, &t("Cancel"));
    d.settle();
    assert_eq!(crate::theme::look().bg, crate::theme::find("vineta").look.bg, "Cancel goes back");
    assert_eq!(crate::theme::current().id, "skin:Prueba UI");
    d.close(&prefs);
    // The comic pieces: masthead, stamp, balloon.
    d.settle();
    assert!(d.has(MAIN, "COMIX"), "masthead");
    assert!(d.has(MAIN, &t("HERE")), "stamp on the current page");
    d.app.set_message("Hola desde un globo".into());
    d.settle();
    assert!(d.has(MAIN, "Hola desde un globo"));
    d.shot(MAIN, "82-vineta-globo");
    // A modern theme: line icons in the colours of the theme.
    d.act(Act::Preferences);
    d.click(&prefs, "Prueba UI");
    d.click(&prefs, "Moderno oscuro");
    d.settle();
    d.settle();
    assert!(d.app.icons.key.starts_with("linea"));
    assert!(!d.has(MAIN, "COMIX"), "no masthead outside the comic theme");
    d.close(&prefs);
    d.shot(MAIN, "83-moderno-oscuro");
    let _ = std::fs::remove_file(file);
}