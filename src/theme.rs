//! theme.rs - Themes and skins.
//!
//! A theme says how every widget of `gtk.rs` is painted: its colours, the
//! shape of its buttons (Clearlooks gradients, flat, or inked like a comic
//! book), its fonts and its icon set. The themes that come with Comix are
//! built in; skins are the same thing saved in a `.comixskin` file (JSON) in
//! the `skins` folder of the configuration, so people can make and share
//! their own.
//!
//! Copyright © 2026 Sebastian Sotomontes. GPL v2 or later.

use egui::Color32;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// How the widgets are drawn.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    /// GTK+ 2 / Clearlooks: gradients, etched lines, rounded corners.
    #[default]
    Gtk,
    /// Flat surfaces, thin borders, accent colour.
    Flat,
    /// Inked comic book: thick black lines, hard shadows, halftone dots.
    Comic,
}

/// The typefaces of a theme.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Fonts {
    /// DejaVu Sans, the font of GNOME in 2009.
    #[default]
    Dejavu,
    /// Inter.
    Inter,
    /// Comic Neue for text, Bangers for headings.
    Comic,
}

/// Everything the painting code needs, small enough to copy each time.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub style: Style,
    /// Window and dialog background.
    #[serde(with = "hex")]
    pub bg: Color32,
    /// Text on `bg`.
    #[serde(with = "hex")]
    pub fg: Color32,
    /// Background of entries, lists and check boxes.
    #[serde(with = "hex")]
    pub base: Color32,
    /// Text on `base`.
    #[serde(with = "hex")]
    pub text: Color32,
    /// Selection and highlighted menu items.
    #[serde(with = "hex")]
    pub sel_bg: Color32,
    #[serde(with = "hex")]
    pub sel_fg: Color32,
    /// Lines and borders (flat and comic styles; Clearlooks shades `bg`).
    #[serde(with = "hex")]
    pub ink: Color32,
    /// A second colour: menubar of the comic style, toggles, focus.
    #[serde(with = "hex")]
    pub accent: Color32,
    /// Text on `accent`.
    #[serde(with = "hex")]
    pub accent_fg: Color32,
    #[serde(with = "hex")]
    pub tooltip_bg: Color32,
    /// The box with the cover and title (library, properties).
    #[serde(with = "hex")]
    pub info_bg: Color32,
    #[serde(with = "hex")]
    pub info_border: Color32,
    /// Default background behind the pages.
    #[serde(with = "hex")]
    pub viewer_bg: Color32,
    /// Corner radius of buttons, in points.
    pub radius: f32,
    /// Width of borders, in points.
    pub line: f32,
    /// Strength of the Clearlooks gradients (0 = flat, 1 = as in 2009).
    pub depth: f32,
    /// Offset of the hard shadow of buttons and boxes (comic style).
    pub shadow: f32,
    /// Halftone dots on bars and pressed buttons (comic style).
    pub halftone: bool,
    /// Size of the text.
    pub font_size: f32,
}

impl Default for Look {
    fn default() -> Self {
        CLEARLOOKS
    }
}

/// A theme, built in or loaded from a skin file.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    /// Built in: its fixed id. Skin: "skin:" + the name of the file.
    #[serde(skip)]
    pub id: String,
    pub name: String,
    pub author: String,
    pub fonts: Fonts,
    /// Icon set: "tango", "linea" or "vineta".
    pub icons: String,
    #[serde(flatten)]
    pub look: Look,
}

impl Default for Theme {
    fn default() -> Self {
        Theme { id: DEFAULT_ID.into(), name: "Clearlooks".into(), author: "Comix".into(), fonts: Fonts::Dejavu, icons: "tango".into(), look: CLEARLOOKS }
    }
}

pub const DEFAULT_ID: &str = "clearlooks";
pub const SKIN_EXT: &str = "comixskin";

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// The look of Comix 4 (GNOME 2.26, Clearlooks).
pub const CLEARLOOKS: Look = Look {
    style: Style::Gtk,
    bg: rgb(0xED, 0xEC, 0xEB),
    fg: rgb(0x00, 0x00, 0x00),
    base: rgb(0xFF, 0xFF, 0xFF),
    text: rgb(0x1A, 0x1A, 0x1A),
    sel_bg: rgb(0x86, 0xAB, 0xD9),
    sel_fg: rgb(0xFF, 0xFF, 0xFF),
    ink: rgb(0x8A, 0x89, 0x88),
    accent: rgb(0x86, 0xAB, 0xD9),
    accent_fg: rgb(0xFF, 0xFF, 0xFF),
    tooltip_bg: rgb(0xF5, 0xF5, 0xB5),
    info_bg: rgb(0xDD, 0xDD, 0xBB),
    info_border: rgb(0x33, 0x33, 0x33),
    viewer_bg: rgb(0x1E, 0x1E, 0x1E),
    radius: 3.0,
    line: 1.0,
    depth: 1.0,
    shadow: 0.0,
    halftone: false,
    font_size: 13.0,
};

/// The themes that come with Comix.
pub fn builtins() -> Vec<Theme> {
    let t = |id: &str, name: &str, fonts: Fonts, icons: &str, look: Look| Theme { id: id.into(), name: name.into(), author: "Comix".into(), fonts, icons: icons.into(), look };
    vec![
        t(DEFAULT_ID, "Clearlooks", Fonts::Dejavu, "tango", CLEARLOOKS),
        // Square, cooler grey, darker selection: the industrial look of 2009.
        t(
            "industrial",
            "Industrial",
            Fonts::Dejavu,
            "tango",
            Look {
                bg: rgb(0xE8, 0xE8, 0xE7),
                sel_bg: rgb(0x58, 0x6E, 0x86),
                accent: rgb(0x58, 0x6E, 0x86),
                info_bg: rgb(0xE0, 0xE2, 0xE4),
                tooltip_bg: rgb(0xFF, 0xFF, 0xE1),
                radius: 0.0,
                depth: 0.55,
                ..CLEARLOOKS
            },
        ),
        // White and quiet, almost no relief.
        t(
            "niebla",
            "Niebla",
            Fonts::Dejavu,
            "tango",
            Look {
                bg: rgb(0xF6, 0xF6, 0xF5),
                sel_bg: rgb(0x9C, 0xA9, 0xB8),
                accent: rgb(0x9C, 0xA9, 0xB8),
                info_bg: rgb(0xEE, 0xEE, 0xEC),
                info_border: rgb(0xB0, 0xB0, 0xAE),
                radius: 2.0,
                depth: 0.2,
                ..CLEARLOOKS
            },
        ),
        t(
            "moderno",
            "Moderno",
            Fonts::Inter,
            "linea",
            Look {
                style: Style::Flat,
                bg: rgb(0xF3, 0xF4, 0xF6),
                fg: rgb(0x1F, 0x23, 0x28),
                base: rgb(0xFF, 0xFF, 0xFF),
                text: rgb(0x1F, 0x23, 0x28),
                sel_bg: rgb(0x2F, 0x6F, 0xB3),
                sel_fg: rgb(0xFF, 0xFF, 0xFF),
                ink: rgb(0xD2, 0xD6, 0xDC),
                accent: rgb(0x2F, 0x6F, 0xB3),
                accent_fg: rgb(0xFF, 0xFF, 0xFF),
                tooltip_bg: rgb(0xFF, 0xFF, 0xFF),
                info_bg: rgb(0xFF, 0xFF, 0xFF),
                info_border: rgb(0xD2, 0xD6, 0xDC),
                viewer_bg: rgb(0x26, 0x29, 0x2E),
                radius: 6.0,
                line: 1.0,
                depth: 0.0,
                shadow: 0.0,
                halftone: false,
                font_size: 13.5,
            },
        ),
        t(
            "moderno-oscuro",
            "Moderno oscuro",
            Fonts::Inter,
            "linea",
            Look {
                style: Style::Flat,
                bg: rgb(0x24, 0x26, 0x2A),
                fg: rgb(0xE4, 0xE6, 0xEA),
                base: rgb(0x1B, 0x1D, 0x20),
                text: rgb(0xE4, 0xE6, 0xEA),
                sel_bg: rgb(0x3E, 0x72, 0xAC),
                sel_fg: rgb(0xFF, 0xFF, 0xFF),
                ink: rgb(0x3A, 0x3D, 0x43),
                accent: rgb(0x3E, 0x72, 0xAC),
                accent_fg: rgb(0xFF, 0xFF, 0xFF),
                tooltip_bg: rgb(0x3A, 0x3D, 0x43),
                info_bg: rgb(0x2C, 0x2F, 0x34),
                info_border: rgb(0x3A, 0x3D, 0x43),
                viewer_bg: rgb(0x16, 0x17, 0x19),
                radius: 6.0,
                line: 1.0,
                depth: 0.0,
                shadow: 0.0,
                halftone: false,
                font_size: 13.5,
            },
        ),
        // The program as a comic book: newsprint white, black ink, the
        // yellow of captions and the red of a masthead.
        t(
            "vineta",
            "Viñeta",
            Fonts::Comic,
            "vineta",
            Look {
                style: Style::Comic,
                bg: rgb(0xFF, 0xFF, 0xFF),
                fg: rgb(0x14, 0x14, 0x14),
                base: rgb(0xFF, 0xFF, 0xFF),
                text: rgb(0x14, 0x14, 0x14),
                sel_bg: rgb(0xFF, 0xD4, 0x1F),
                sel_fg: rgb(0x14, 0x14, 0x14),
                ink: rgb(0x14, 0x14, 0x14),
                accent: rgb(0xD9, 0x23, 0x2E),
                accent_fg: rgb(0xFF, 0xFF, 0xFF),
                tooltip_bg: rgb(0xFF, 0xF1, 0x9C),
                info_bg: rgb(0xFF, 0xE6, 0x5C),
                info_border: rgb(0x14, 0x14, 0x14),
                viewer_bg: rgb(0x2E, 0x8F, 0xC9),
                radius: 0.0,
                line: 2.0,
                depth: 0.0,
                shadow: 3.0,
                halftone: true,
                font_size: 14.5,
            },
        ),
    ]
}

// --------------------------------------------------------------------------
// Current theme
// --------------------------------------------------------------------------

// Painting happens on the thread of the window only, so the theme belongs
// to that thread (and the tests, which run windows in parallel threads, do
// not see each other's theme).
thread_local! {
    static LOOK: std::cell::Cell<Look> = const { std::cell::Cell::new(CLEARLOOKS) };
    static CURRENT: std::cell::RefCell<Option<Arc<Theme>>> = const { std::cell::RefCell::new(None) };
}

/// The look used to paint right now.
pub fn look() -> Look {
    LOOK.with(|l| l.get())
}

/// The current theme.
pub fn current() -> Arc<Theme> {
    CURRENT.with_borrow(|c| c.clone()).unwrap_or_else(|| Arc::new(Theme::default()))
}

/// Make <t> the current theme (fonts and egui visuals: see `apply`).
pub fn set_current(t: Theme) {
    LOOK.with(|l| l.set(t.look));
    CURRENT.with_borrow_mut(|c| *c = Some(Arc::new(t)));
}

/// The theme with <id>: built in, or "skin:<name>" from the skins folder.
/// Unknown ids give Clearlooks.
pub fn find(id: &str) -> Theme {
    if let Some(name) = id.strip_prefix("skin:") {
        if let Some(t) = load_skin(&skins_dir().join(format!("{name}.{SKIN_EXT}"))) {
            return t;
        }
    }
    builtins().into_iter().find(|t| t.id == id).unwrap_or_default()
}

/// Built-in themes followed by the skins found on disk.
pub fn all() -> Vec<Theme> {
    let mut v = builtins();
    v.extend(list_skins());
    v
}


// --------------------------------------------------------------------------
// Fonts and egui visuals
// --------------------------------------------------------------------------

/// Fonts of the operating system used for glyphs the bundled fonts lack (CJK).
fn system_cjk_fonts() -> &'static [Vec<u8>] {
    static CJK: std::sync::OnceLock<Vec<Vec<u8>>> = std::sync::OnceLock::new();
    CJK.get_or_init(|| {
        let c: &[&str] = if cfg!(windows) {
            &["msyh.ttc", "msgothic.ttc", "malgun.ttf"]
        } else {
            &[
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
                "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
                "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
                "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
            ]
        };
        let dir = if cfg!(windows) { PathBuf::from(std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into())).join("Fonts") } else { PathBuf::new() };
        c.iter().map(|f| dir.join(f)).filter(|p| p.is_file()).filter_map(|p| std::fs::read(p).ok()).collect()
    })
}

const FONT_FILES: [(&str, &[u8]); 12] = [
    ("dejavu", include_bytes!("../assets/fonts/DejaVuSans.ttf")),
    ("dejavu-bold", include_bytes!("../assets/fonts/DejaVuSans-Bold.ttf")),
    ("dejavu-italic", include_bytes!("../assets/fonts/DejaVuSans-Oblique.ttf")),
    ("dejavu-mono", include_bytes!("../assets/fonts/DejaVuSansMono.ttf")),
    ("inter", include_bytes!("../assets/fonts/Inter-Regular.ttf")),
    ("inter-semibold", include_bytes!("../assets/fonts/Inter-SemiBold.ttf")),
    ("inter-bold", include_bytes!("../assets/fonts/Inter-Bold.ttf")),
    ("inter-italic", include_bytes!("../assets/fonts/Inter-Italic.ttf")),
    ("comicneue", include_bytes!("../assets/fonts/ComicNeue-Regular.ttf")),
    ("comicneue-bold", include_bytes!("../assets/fonts/ComicNeue-Bold.ttf")),
    ("comicneue-italic", include_bytes!("../assets/fonts/ComicNeue-Italic.ttf")),
    ("bangers", include_bytes!("../assets/fonts/Bangers-Regular.ttf")),
];

/// egui fonts for <fonts>: text, bold, italic, headings and monospace.
pub fn font_definitions(fonts: Fonts) -> egui::FontDefinitions {
    use egui::{FontData, FontFamily};
    let mut f = egui::FontDefinitions::default();
    for (n, d) in FONT_FILES {
        f.font_data.insert(n.into(), Arc::new(FontData::from_static(d)));
    }
    let mut fallback = vec!["dejavu".to_string()];
    for (i, d) in system_cjk_fonts().iter().enumerate() {
        f.font_data.insert(format!("cjk{i}"), Arc::new(FontData::from_owned(d.clone())));
        fallback.push(format!("cjk{i}"));
    }
    let (text, bold, italic, heading) = match fonts {
        Fonts::Dejavu => ("dejavu", "dejavu-bold", "dejavu-italic", "dejavu-bold"),
        Fonts::Inter => ("inter", "inter-semibold", "inter-italic", "inter-bold"),
        Fonts::Comic => ("comicneue", "comicneue-bold", "comicneue-italic", "bangers"),
    };
    for (fam, main) in [
        (FontFamily::Proportional, text),
        (FontFamily::Name("Bold".into()), bold),
        (FontFamily::Name("Italic".into()), italic),
        (FontFamily::Name("Heading".into()), heading),
        (FontFamily::Monospace, "dejavu-mono"),
    ] {
        // Glyphs a face lacks come from DejaVu, then from the CJK fonts.
        let mut v = vec![main.to_string()];
        if main == "bangers" {
            v.push("comicneue-bold".into());
        }
        v.extend(fallback.iter().filter(|x| *x != main).cloned());
        f.families.insert(fam, v);
    }
    f
}

/// Make <t> current and give egui its fonts and colours.
pub fn apply(ctx: &egui::Context, t: &Theme) {
    set_current(t.clone());
    // The fonts are given again only when they change (it costs a moment).
    let key = egui::Id::unique("comix-theme-fonts");
    if ctx.data(|d| d.get_temp::<Fonts>(key)) != Some(t.fonts) {
        ctx.set_fonts(font_definitions(t.fonts));
        ctx.data_mut(|d| d.insert_temp(key, t.fonts));
    }
    let l = t.look;
    ctx.all_styles_mut(|s| {
        s.override_font_id = Some(egui::FontId::new(l.font_size, egui::FontFamily::Proportional));
        let v = &mut s.visuals;
        v.override_text_color = Some(l.fg);
        v.window_fill = l.tooltip_bg;
        v.panel_fill = l.bg;
        v.extreme_bg_color = l.base;
        v.window_stroke = egui::Stroke::new(if l.style == Style::Comic { l.line } else { 1.0 }, if l.style == Style::Gtk { Color32::BLACK } else { l.ink });
        v.window_corner_radius = egui::CornerRadius::same(if l.style == Style::Flat { l.radius as u8 } else { 0 });
        v.selection.bg_fill = if l.style == Style::Comic { l.sel_bg } else { l.sel_bg.gamma_multiply(if l.is_dark() { 0.7 } else { 1.0 }) };
        v.selection.stroke = egui::Stroke::new(1.0, l.sel_fg);
        v.text_cursor.stroke = egui::Stroke::new(if l.style == Style::Comic { 2.0 } else { 1.5 }, l.text);
        v.hyperlink_color = l.accent;
    });
}
// --------------------------------------------------------------------------
// Skins
// --------------------------------------------------------------------------

pub fn skins_dir() -> PathBuf {
    crate::prefs::config_dir().join("skins")
}

/// Read a skin file. Missing keys take the Clearlooks values.
pub fn load_skin(path: &Path) -> Option<Theme> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut t: Theme = serde_json::from_str(&text).ok()?;
    let stem = path.file_stem()?.to_string_lossy().to_string();
    t.id = format!("skin:{stem}");
    if t.name.trim().is_empty() {
        t.name = stem;
    }
    t.look.sanitize();
    Some(t)
}

/// Save <t> as a skin; returns its path. The file name comes from the name.
pub fn save_skin(t: &Theme, dir: &Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(format!("{}.{SKIN_EXT}", file_stem_for(&t.name)));
    let json = serde_json::to_string_pretty(t).map_err(std::io::Error::other)?;
    std::fs::write(&path, json)?;
    Ok(path)
}

/// Copy a skin file someone shared into the skins folder; returns its theme.
pub fn import_skin(src: &Path) -> Option<Theme> {
    let t = load_skin(src)?;
    let path = save_skin(&t, &skins_dir()).ok()?;
    load_skin(&path)
}

pub fn list_skins() -> Vec<Theme> {
    let mut v: Vec<Theme> = std::fs::read_dir(skins_dir())
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case(SKIN_EXT)))
        .filter_map(|p| load_skin(&p))
        .collect();
    v.sort_by_key(|t| t.name.to_lowercase());
    v
}

/// A file name made from a skin name (no path characters).
pub fn file_stem_for(name: &str) -> String {
    let s: String = name.trim().chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' { c } else { '_' }).collect();
    let s = s.trim().to_string();
    if s.is_empty() { "piel".into() } else { s }
}

impl Look {
    /// Keep the numbers of a hand-written skin within sane limits.
    pub fn sanitize(&mut self) {
        self.radius = self.radius.clamp(0.0, 12.0);
        self.line = self.line.clamp(1.0, 4.0);
        self.depth = self.depth.clamp(0.0, 1.5);
        self.shadow = self.shadow.clamp(0.0, 8.0);
        self.font_size = self.font_size.clamp(10.0, 20.0);
    }

    /// True if the background is dark (text and icons must be light).
    pub fn is_dark(&self) -> bool {
        luma(self.bg) < 0.45
    }
}

pub fn luma(c: Color32) -> f32 {
    (0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32) / 255.0
}

pub fn to_hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

pub fn from_hex(s: &str) -> Option<Color32> {
    let s = s.trim().trim_start_matches('#');
    let v = |i: usize| u8::from_str_radix(s.get(i..i + 2)?, 16).ok();
    match s.len() {
        6 => Some(Color32::from_rgb(v(0)?, v(2)?, v(4)?)),
        3 => {
            let d = |i: usize| u8::from_str_radix(s.get(i..i + 1)?, 16).ok().map(|x| x * 17);
            Some(Color32::from_rgb(d(0)?, d(1)?, d(2)?))
        }
        _ => None,
    }
}

mod hex {
    use egui::Color32;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(c: &Color32, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&super::to_hex(*c))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Color32, D::Error> {
        let s = String::deserialize(d)?;
        super::from_hex(&s).ok_or_else(|| serde::de::Error::custom(format!("not a colour: {s}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skins_round_trip_and_fill_gaps() {
        let dir = std::env::temp_dir().join(format!("comix-skins-{}", std::process::id()));
        let mut t = builtins().into_iter().find(|t| t.id == "vineta").unwrap();
        t.name = "Mi piel: roja/azul".into();
        t.look.accent = Color32::from_rgb(1, 2, 3);
        let p = save_skin(&t, &dir).unwrap();
        assert_eq!(p.file_name().unwrap().to_string_lossy(), "Mi piel_ roja_azul.comixskin");
        let back = load_skin(&p).unwrap();
        assert_eq!(back.look, t.look);
        assert_eq!(back.fonts, Fonts::Comic);
        assert_eq!(back.id, "skin:Mi piel_ roja_azul");
        // A hand-written skin with only some keys and silly numbers.
        let q = dir.join("corta.comixskin");
        std::fs::write(&q, r##"{"name":"Corta","bg":"#123","radius":99,"style":"flat"}"##).unwrap();
        let c = load_skin(&q).unwrap();
        assert_eq!(c.look.bg, Color32::from_rgb(0x11, 0x22, 0x33));
        assert_eq!(c.look.radius, 12.0);
        assert_eq!(c.look.style, Style::Flat);
        assert_eq!(c.look.sel_bg, CLEARLOOKS.sel_bg);
        // Not a skin.
        std::fs::write(&q, "hola").unwrap();
        assert!(load_skin(&q).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn builtin_text_is_readable() {
        // WCAG contrast of text against what it is drawn on.
        fn contrast(a: Color32, b: Color32) -> f32 {
            let lin = |v: u8| {
                let v = v as f32 / 255.0;
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            let l = |c: Color32| 0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b());
            let (x, y) = (l(a), l(b));
            (x.max(y) + 0.05) / (x.min(y) + 0.05)
        }
        let mut bad = Vec::new();
        for t in builtins() {
            let l = t.look;
            for (what, fg, bg) in [("window", l.fg, l.bg), ("tooltip", l.fg, l.tooltip_bg), ("field", l.text, l.base), ("selection", l.sel_fg, l.sel_bg), ("accent", l.accent_fg, l.accent), ("info", l.fg, l.info_bg)] {
                let c = contrast(fg, bg);
                // The GTK2 themes keep the selection blue of 2009 as it was.
                let era = l.style == Style::Gtk && (what == "selection" || what == "accent");
                if c < 4.5 && !era {
                    bad.push(format!("{}: {what} {c:.2}", t.id));
                }
            }
        }
        assert!(bad.is_empty(), "low contrast: {bad:#?}");
    }

    #[test]
    fn builtin_ids_are_unique_and_found() {
        let b = builtins();
        for t in &b {
            assert_eq!(b.iter().filter(|x| x.id == t.id).count(), 1);
            assert_eq!(find(&t.id).name, t.name);
        }
        assert_eq!(find("no-existe").id, DEFAULT_ID);
    }
}
