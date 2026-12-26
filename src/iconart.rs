//! iconart.rs - The icon sets of the themes, drawn for Comix.
//!
//! Every icon is drawn once, on a 24 x 24 grid, with a few kinds of shapes:
//!
//!   o  line          w  paper with a line     p  first colour with a line
//!   s  second colour  a  third colour          k  solid ink
//!   kl thick line    x  paper-coloured line   d  dashed line
//!
//! Each set paints those kinds its own way: "linea" (modern themes) with a
//! thin stroke in the colour of the text and soft tints, "vineta" (comic
//! book) with thick black ink, the yellow, cyan and red of cheap printing
//! and a hard shadow. The GTK+ 2 themes keep the Tango icons of 2009.
//!
//! Copyright © 2026 Sebastian Sotomontes. GPL v2 or later.

use crate::theme::{Look, Style};
use egui::{Color32, ColorImage};

/// The icon sets that are drawn (not loaded from PNG files).
pub const SETS: [&str; 2] = ["linea", "vineta"];

/// Names of every drawn icon (the same names as the Tango ones).
pub fn names() -> Vec<&'static str> {
    vec![
        "comix-comments", "comix-double-page", "comix-fitbest", "comix-fitheight", "comix-fitmanual", "comix-fitwidth",
        "comix-flip-horizontal", "comix-flip-vertical", "comix-rotate-180", "comix-rotate-270", "comix-rotate-90",
        "comix-thumbnails", "comix-transform", "comix-lens", "comix-library", "comix-manga", "comix-add-bookmark",
        "comix-archive", "comix-enhance-image", "comix-image", "comix-zoom", "go-first", "go-previous", "go-next",
        "go-last", "go-first-22", "go-previous-22", "go-next-22", "go-last-22", "open", "properties", "save-as", "clear",
        "copy", "delete", "add", "remove", "play", "stop", "quit", "fullscreen", "find", "refresh", "jump", "preferences",
        "about", "edit", "folder", "missing", "dialog-information", "dialog-warning", "dialog-error", "dialog-question",
    ]
}

const FRAME: &str = r#"<rect class="w" x="3" y="3" width="18" height="18" rx="1.5"/>"#;
const PAGE: &str = r#"<rect class="w" x="5" y="3" width="14" height="18" rx="1.5"/>"#;
const BACK_FOLDER: &str = r#"<path class="s" d="M3 6.5A1.5 1.5 0 0 1 4.5 5H9l2 2h8.5A1.5 1.5 0 0 1 21 8.5V18H3z"/>"#;

/// The drawing of <name> (SVG elements on the 24 x 24 grid).
pub fn geometry(name: &str) -> Option<String> {
    let name = name.strip_suffix("-22").unwrap_or(name);
    let g = match name {
        "comix-comments" => r#"<path class="w" d="M4 4.5h16a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1h-9l-5 4.5v-4.5H4a1 1 0 0 1-1-1v-9a1 1 0 0 1 1-1z"/><path class="o" d="M7 8.5h10M7 11.5h7"/>"#.into(),
        "comix-double-page" => r#"<path class="w" d="M12 6.5C10 5 7 4.5 3.5 5v13.5c3.5-.5 6.5 0 8.5 1.5z"/><path class="p" d="M12 6.5c2-1.5 5-2 8.5-1.5v13.5c-3.5-.5-6.5 0-8.5 1.5z"/><path class="o" d="M6 9c1.5-.2 2.8 0 4 .5M6 12c1.5-.2 2.8 0 4 .5M14 9.5c1.2-.5 2.5-.7 4-.5M14 12.5c1.2-.5 2.5-.7 4-.5"/>"#.into(),
        "comix-fitbest" => format!(r#"{FRAME}<path class="o" d="M7.5 7.5l3 3M16.5 7.5l-3 3M7.5 16.5l3-3M16.5 16.5l-3-3"/><path class="k" d="M6 6h4.2L6 10.2zM18 6v4.2L13.8 6zM6 18v-4.2L10.2 18zM18 18h-4.2l4.2-4.2z"/>"#),
        "comix-fitwidth" => format!(r#"{FRAME}<path class="o" d="M8 12h8"/><path class="k" d="M5.5 12L9 8.5v7zM18.5 12L15 8.5v7z"/>"#),
        "comix-fitheight" => format!(r#"{FRAME}<path class="o" d="M12 8v8"/><path class="k" d="M12 5.5L8.5 9h7zM12 18.5L8.5 15h7z"/>"#),
        "comix-fitmanual" => format!(r#"{FRAME}<circle class="p" cx="11" cy="11" r="3.6"/><path class="kl" d="M13.7 13.7l3.3 3.3"/>"#),
        "comix-flip-horizontal" => r#"<path class="p" d="M10 5v14L3 12z"/><path class="w" d="M14 5v14l7-7z"/><path class="d" d="M12 2.5v19"/>"#.into(),
        "comix-flip-vertical" => r#"<path class="p" d="M5 10h14L12 3z"/><path class="w" d="M5 14h14l-7 7z"/><path class="d" d="M2.5 12h19"/>"#.into(),
        "comix-rotate-90" => r#"<rect class="w" x="3.5" y="9" width="10" height="12" rx="1"/><path class="o" d="M8.5 5.5a8 8 0 0 1 11 7"/><path class="k" d="M16.6 12h5.4l-2.7 3.8z"/>"#.into(),
        "comix-rotate-270" => r#"<rect class="w" x="10.5" y="9" width="10" height="12" rx="1"/><path class="o" d="M15.5 5.5a8 8 0 0 0-11 7"/><path class="k" d="M2 12h5.4l-2.7 3.8z"/>"#.into(),
        "comix-rotate-180" => r#"<rect class="w" x="8" y="9.5" width="8" height="11" rx="1"/><path class="o" d="M4 14.5a8 8 0 0 1 15.2-4.6"/><path class="k" d="M16.8 10.6l4.9-1.2-1 4.9z"/><path class="kl" d="M10.5 17.5h3"/>"#.into(),
        "comix-thumbnails" => r#"<rect class="p" x="4" y="3" width="7" height="5" rx="1"/><rect class="w" x="13" y="3" width="7" height="5" rx="1"/><rect class="w" x="4" y="10" width="7" height="5" rx="1"/><rect class="w" x="13" y="10" width="7" height="5" rx="1"/><rect class="w" x="4" y="17" width="7" height="4" rx="1"/><rect class="w" x="13" y="17" width="7" height="4" rx="1"/>"#.into(),
        "comix-transform" => r#"<rect class="d" x="4" y="4" width="16" height="16"/><rect class="p" x="7" y="7" width="10" height="10" transform="rotate(18 12 12)"/><rect class="k" x="2.5" y="2.5" width="3" height="3"/><rect class="k" x="18.5" y="18.5" width="3" height="3"/>"#.into(),
        "comix-lens" => r#"<circle class="p" cx="10" cy="10" r="6.5"/><path class="a" d="M14.6 16l1.4-1.4 5 5a1 1 0 0 1-1.4 1.4z"/><path class="x" d="M7 8a3.5 3.5 0 0 1 3-2"/>"#.into(),
        "comix-zoom" | "find" => {
            let plus = if name == "comix-zoom" { r#"<path class="o" d="M7.2 10h5.6M10 7.2v5.6"/>"# } else { "" };
            format!(r#"<circle class="w" cx="10" cy="10" r="6.5"/><path class="a" d="M14.6 16l1.4-1.4 5 5a1 1 0 0 1-1.4 1.4z"/>{plus}"#)
        }
        "comix-library" => r#"<rect class="a" x="3.5" y="6" width="4" height="14"/><rect class="p" x="7.5" y="3.5" width="4.5" height="16.5"/><path class="s" d="M13 6.8l3.9-1 3.6 13.6-3.9 1z"/><path class="o" d="M2.5 20.5h19"/>"#.into(),
        "comix-manga" => format!(r#"{PAGE}<path class="a" d="M16.5 10.5H12V7.5L7.5 12l4.5 4.5v-3h4.5z"/>"#),
        "comix-add-bookmark" => r#"<path class="a" d="M6 3h12v18l-6-4.5L6 21z"/><path class="x" d="M12 6.5v6M9 9.5h6"/>"#.into(),
        "comix-archive" => r#"<rect class="p" x="3" y="5" width="18" height="4" rx="1"/><path class="s" d="M4.5 9h15v10a1.5 1.5 0 0 1-1.5 1.5H6A1.5 1.5 0 0 1 4.5 19z"/><path class="kl" d="M10 12.5h4"/>"#.into(),
        "comix-enhance-image" => r#"<circle class="w" cx="12" cy="12" r="5.5"/><path class="k" d="M12 6.5a5.5 5.5 0 0 1 0 11z"/><path class="o" d="M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4"/>"#.into(),
        "comix-image" => r#"<rect class="w" x="3" y="5" width="18" height="14" rx="1.5"/><path class="s" d="M4 18l5-6 4 4.5 2.5-2.5 4.5 4z"/><circle class="p" cx="16" cy="9.5" r="2"/>"#.into(),
        "go-next" => r#"<path class="p" d="M4 9h8V5l8 7-8 7v-4H4z"/>"#.into(),
        "go-previous" => r#"<path class="p" d="M20 9h-8V5l-8 7 8 7v-4h8z"/>"#.into(),
        "go-first" => r#"<rect class="k" x="3" y="5" width="3" height="14" rx="1"/><path class="p" d="M21 9h-6.5V5L7.5 12l7 7v-4H21z"/>"#.into(),
        "go-last" => r#"<rect class="k" x="18" y="5" width="3" height="14" rx="1"/><path class="p" d="M3 9h6.5V5l7 7-7 7v-4H3z"/>"#.into(),
        "open" => r#"<path class="s" d="M3 6.5A1.5 1.5 0 0 1 4.5 5H9l2 2h7.5A1.5 1.5 0 0 1 20 8.5V10H6L3 18z"/><path class="p" d="M2.5 19l2.8-8.2A1.2 1.2 0 0 1 6.4 10H22l-2.6 8.2a1.2 1.2 0 0 1-1.1.8z"/>"#.into(),
        "folder" => format!(r#"{BACK_FOLDER}<path class="p" d="M3 10h18v8a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1z"/>"#),
        "properties" => r#"<path class="w" d="M6 3h8l4 4v14H6z"/><path class="o" d="M14 3v4h4M9 11h6M9 14h6M9 17h4"/>"#.into(),
        "save-as" => r#"<path class="s" d="M4 4h12.5L20 7.5V20H4z"/><rect class="w" x="7" y="4" width="8.5" height="5"/><rect class="w" x="6.5" y="12.5" width="11" height="7.5"/><path class="o" d="M9 15.5h6M9 18h4"/>"#.into(),
        "clear" => r#"<path class="w" d="M9.5 19.5l-5.5-5.5 9.5-9.5 7 7-6.5 6.5z"/><path class="a" d="M9.5 19.5l-5.5-5.5 4.5-4.5 5.5 5.5z"/><path class="o" d="M13 20.5h7.5"/>"#.into(),
        "copy" => r#"<rect class="w" x="3.5" y="3.5" width="11" height="13" rx="1.5"/><rect class="p" x="9.5" y="7.5" width="11" height="13" rx="1.5"/>"#.into(),
        "delete" => r#"<path class="s" d="M6 7h12l-1 13a1.5 1.5 0 0 1-1.5 1.4h-7A1.5 1.5 0 0 1 7 20z"/><path class="o" d="M3.5 7h17M9 7V4.5h6V7M10 10.5v7M14 10.5v7"/>"#.into(),
        "add" => r#"<path class="p" d="M10 4h4v6h6v4h-6v6h-4v-6H4v-4h6z"/>"#.into(),
        "remove" => r#"<path class="a" d="M4 10h16v4H4z"/>"#.into(),
        "play" => r#"<path class="p" d="M7 4.5v15l12-7.5z"/>"#.into(),
        "stop" | "dialog-error" => r#"<circle class="a" cx="12" cy="12" r="9"/><path class="x" d="M8.5 8.5l7 7M15.5 8.5l-7 7"/>"#.into(),
        "quit" => r#"<path class="s" d="M4.5 3h9v18h-9z"/><circle class="k" cx="7" cy="12" r="1.1"/><path class="p" d="M11.5 10h5V6.5l5.5 5.5-5.5 5.5V14h-5z"/>"#.into(),
        "fullscreen" => r#"<rect class="p" x="8" y="8" width="8" height="8"/><path class="kl" d="M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5"/>"#.into(),
        "refresh" => r#"<path class="o" d="M19 12a7 7 0 0 1-12.4 4.4M5 12a7 7 0 0 1 12.4-4.4"/><path class="p" d="M19 3.5v5.5h-5.5zM5 20.5V15h5.5z"/>"#.into(),
        "jump" => r#"<path class="o" d="M4 18C4 11.5 8.5 7.5 15 7.5"/><path class="p" d="M14.5 3l6 4.5-6 4.5z"/><path class="kl" d="M13 20.5h8"/>"#.into(),
        "preferences" => format!(r#"{}<circle class="w" cx="12" cy="12" r="3.2"/>"#, gear()),
        "about" | "dialog-information" => r#"<circle class="p" cx="12" cy="12" r="9"/><circle class="k" cx="12" cy="7.8" r="1.4"/><path class="kl" d="M12 11v6"/>"#.into(),
        "dialog-warning" => r#"<path class="p" d="M12 3l10 18H2z"/><path class="kl" d="M12 9.5v5.5"/><circle class="k" cx="12" cy="18" r="1.4"/>"#.into(),
        "dialog-question" => r#"<circle class="s" cx="12" cy="12" r="9"/><path class="kl" d="M9.5 9.5a2.5 2.5 0 1 1 3.6 2.2c-.8.4-1.1 1-1.1 1.8v.8"/><circle class="k" cx="12" cy="17.3" r="1.4"/>"#.into(),
        "edit" => r#"<path class="p" d="M4 20l1-4.5L15.5 5a2 2 0 0 1 2.8 0l.7.7a2 2 0 0 1 0 2.8L8.5 19z"/><path class="o" d="M13.5 7l3.5 3.5"/><path class="w" d="M4 20l1-4.5 3.5 3.5z"/>"#.into(),
        "missing" => r#"<rect class="w" x="3" y="5" width="18" height="14" rx="1.5"/><path class="s" d="M4 18l5-6 4 4.5 2.5-2.5 4.5 4z"/><path class="kl" d="M15 4l5 5M20 4l-5 5"/>"#.into(),
        _ => return None,
    };
    Some(g)
}

/// A cog with eight teeth.
fn gear() -> String {
    let (cx, cy) = (12.0f32, 12.0f32);
    let mut d = String::new();
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::TAU / 8.0;
        for (da, r) in [(-0.30f32, 6.6f32), (-0.18, 9.2), (0.18, 9.2), (0.30, 6.6)] {
            let (x, y) = (cx + r * (a + da).cos(), cy + r * (a + da).sin());
            d.push_str(&format!("{}{x:.2} {y:.2}", if d.is_empty() { "M" } else { "L" }));
        }
    }
    d.push('z');
    format!(r#"<path class="s" d="{d}"/>"#)
}

fn css(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

/// The whole SVG of <name> in the icon set <set>, coloured for <look>.
pub fn svg(name: &str, set: &str, look: &Look) -> Option<String> {
    let body = geometry(name)?;
    let style = if set == "vineta" {
        let (ink, paper) = ("#141414", "#ffffff");
        let w = 2.0;
        format!(
            ".o{{fill:none;stroke:{ink};stroke-width:{w}}}.w{{fill:{paper};stroke:{ink};stroke-width:{w}}}.p{{fill:#ffd41f;stroke:{ink};stroke-width:{w}}}.s{{fill:#2e8fc9;stroke:{ink};stroke-width:{w}}}.a{{fill:#d9232e;stroke:{ink};stroke-width:{w}}}.k{{fill:{ink};stroke:none}}.kl{{fill:none;stroke:{ink};stroke-width:3}}.x{{fill:none;stroke:{paper};stroke-width:2.6}}.d{{fill:none;stroke:{ink};stroke-width:1.6;stroke-dasharray:2 2}}"
        )
    } else {
        let ink = css(look.fg);
        let paper = css(look.base);
        let acc = css(look.accent);
        let w = 1.6;
        format!(
            ".o{{fill:none;stroke:{ink};stroke-width:{w}}}.w{{fill:{paper};stroke:{ink};stroke-width:{w}}}.p{{fill:{acc};fill-opacity:.22;stroke:{ink};stroke-width:{w}}}.s{{fill:{ink};fill-opacity:.10;stroke:{ink};stroke-width:{w}}}.a{{fill:{acc};stroke:{ink};stroke-width:{w}}}.k{{fill:{ink};stroke:none}}.kl{{fill:none;stroke:{ink};stroke-width:2.2}}.x{{fill:none;stroke:{paper};stroke-width:2.2}}.d{{fill:none;stroke:{ink};stroke-width:1.2;stroke-dasharray:2 2}}"
        )
    };
    Some(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><style>*{{stroke-linejoin:round;stroke-linecap:round}}{style}</style>{body}</svg>"#
    ))
}

/// Render <name> of <set> at <px> pixels. The comic set gets a hard shadow.
pub fn render(name: &str, set: &str, look: &Look, px: u32) -> Option<ColorImage> {
    let data = svg(name, set, look)?;
    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(data.as_bytes(), &opt, &resvg::usvg::Resolvers::default()).ok()?;
    let comic = set == "vineta";
    // Room for the shadow at the bottom right.
    let off = if comic { (px as f32 / 24.0 * 1.4).max(1.0) } else { 0.0 };
    let scale = (px as f32 - off) / 24.0;
    let mut pm = resvg::tiny_skia::Pixmap::new(px, px)?;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pm.as_mut());
    let src = pm.data().to_vec();
    let mut out = vec![0u8; src.len()];
    let o = off.round() as i64;
    let n = px as i64;
    for y in 0..n {
        for x in 0..n {
            let i = ((y * n + x) * 4) as usize;
            // Premultiplied colour of the icon at this pixel.
            let (r, g, b, a) = (src[i] as f32, src[i + 1] as f32, src[i + 2] as f32, src[i + 3] as f32 / 255.0);
            // The shadow: the shape of the icon moved down and right, in ink.
            let sa = if comic && x >= o && y >= o { src[(((y - o) * n + (x - o)) * 4 + 3) as usize] as f32 / 255.0 } else { 0.0 };
            let ink = 0x14 as f32;
            let oa = a + sa * (1.0 - a);
            let mut px_ = [0u8; 4];
            if oa > 0.0 {
                let c = |v: f32| ((v + ink * sa * (1.0 - a)) / oa).round().clamp(0.0, 255.0) as u8;
                px_ = [c(r), c(g), c(b), (oa * 255.0).round() as u8];
            }
            out[i..i + 4].copy_from_slice(&px_);
        }
    }
    Some(ColorImage::from_rgba_unmultiplied([px as usize, px as usize], &out))
}

/// The icon set of a look when the theme does not name one.
pub fn default_set(look: &Look) -> &'static str {
    match look.style {
        Style::Gtk => "tango",
        Style::Flat => "linea",
        Style::Comic => "vineta",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sheets of every icon: target/ui/iconos-<theme>.png.
    #[test]
    #[ignore]
    fn icon_sheets() {
        std::fs::create_dir_all("target/ui").unwrap();
        for id in ["moderno", "moderno-oscuro", "vineta"] {
            let t = crate::theme::find(id);
            let set = if id == "vineta" { "vineta" } else { "linea" };
            let (px, cols) = (48u32, 12u32);
            let n = names().len() as u32;
            let rows = n.div_ceil(cols);
            let bg = t.look.bg;
            let mut sheet = image::RgbaImage::from_pixel(cols * (px + 16) + 16, rows * (px + 16) + 16, image::Rgba([bg.r(), bg.g(), bg.b(), 255]));
            for (i, name) in names().iter().enumerate() {
                let img = render(name, set, &t.look, px).unwrap();
                let (x0, y0) = (16 + (i as u32 % cols) * (px + 16), 16 + (i as u32 / cols) * (px + 16));
                for (j, p) in img.pixels().iter().enumerate() {
                    let (x, y) = (x0 + j as u32 % px, y0 + j as u32 / px);
                    let d = sheet.get_pixel_mut(x, y);
                    let a = p.a() as u32;
                    for k in 0..3 {
                        let s = [p.r(), p.g(), p.b()][k] as u32;
                        d[k] = ((s * 255 + d[k] as u32 * (255 - a)) / 255).min(255) as u8;
                    }
                }
            }
            sheet.save(format!("target/ui/iconos-{id}.png")).unwrap();
        }
    }

    #[test]
    fn every_icon_draws_in_every_set() {
        for set in SETS {
            for t in crate::theme::builtins() {
                for n in names() {
                    let img = render(n, set, &t.look, 32).unwrap_or_else(|| panic!("{set}/{n}"));
                    let opaque = img.pixels().iter().filter(|p| p.a() > 128).count();
                    assert!(opaque > 20, "{set}/{n} for {} is nearly empty ({opaque})", t.id);
                }
            }
        }
    }
}
