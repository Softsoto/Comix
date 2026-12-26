//! icons.rs - Stock and Comix icons (Comix artwork + Tango, as in 2009).

use std::collections::HashMap;

use egui::{ColorImage, Context, TextureHandle, TextureOptions};

macro_rules! icon {
    ($name:expr, $path:expr) => {
        ($name, include_bytes!(concat!("../assets/icons/", $path)) as &[u8])
    };
}

const ICONS: &[(&str, &[u8])] = &[
    // Comix's own icons
    icon!("comix", "comix/app48.png"),
    icon!("comix-16", "comix/app16.png"),
    icon!("comix-comments", "comix/comments.png"),
    icon!("comix-double-page", "comix/double-page.png"),
    icon!("comix-fitbest", "comix/fitbest.png"),
    icon!("comix-fitheight", "comix/fitheight.png"),
    icon!("comix-fitmanual", "comix/fitmanual.png"),
    icon!("comix-fitwidth", "comix/fitwidth.png"),
    icon!("comix-flip-horizontal", "comix/gimp-flip-horizontal.png"),
    icon!("comix-flip-vertical", "comix/gimp-flip-vertical.png"),
    icon!("comix-rotate-180", "comix/gimp-rotate-180.png"),
    icon!("comix-rotate-270", "comix/gimp-rotate-270.png"),
    icon!("comix-rotate-90", "comix/gimp-rotate-90.png"),
    icon!("comix-thumbnails", "comix/gimp-thumbnails.png"),
    icon!("comix-transform", "comix/gimp-transform.png"),
    icon!("comix-lens", "comix/lens.png"),
    icon!("comix-library", "comix/library.png"),
    icon!("comix-manga", "comix/manga.png"),
    icon!("comix-add-bookmark", "comix/tango-add-bookmark.png"),
    icon!("comix-archive", "comix/tango-archive.png"),
    icon!("comix-enhance-image", "comix/tango-enhance-image.png"),
    icon!("comix-image", "comix/tango-image.png"),
    icon!("comix-zoom", "comix/zoom.png"),
    // GTK stock icons (Tango)
    icon!("go-first", "tango16/go-first.png"),
    icon!("go-previous", "tango16/go-previous.png"),
    icon!("go-next", "tango16/go-next.png"),
    icon!("go-last", "tango16/go-last.png"),
    icon!("go-first-22", "tango22/go-first.png"),
    icon!("go-previous-22", "tango22/go-previous.png"),
    icon!("go-next-22", "tango22/go-next.png"),
    icon!("go-last-22", "tango22/go-last.png"),
    icon!("open", "tango16/document-open.png"),
    icon!("properties", "tango16/document-properties.png"),
    icon!("save-as", "tango16/document-save-as.png"),
    icon!("clear", "tango16/edit-clear.png"),
    icon!("copy", "tango16/edit-copy.png"),
    icon!("delete", "tango16/edit-delete.png"),
    icon!("add", "tango16/list-add.png"),
    icon!("remove", "tango16/list-remove.png"),
    icon!("play", "tango16/media-playback-start.png"),
    icon!("stop", "tango16/process-stop.png"),
    icon!("quit", "tango16/system-log-out.png"),
    icon!("fullscreen", "tango16/view-fullscreen.png"),
    icon!("find", "tango16/edit-find.png"),
    icon!("refresh", "tango16/view-refresh.png"),
    icon!("jump", "tango16/go-jump.png"),
    icon!("preferences", "tango16/preferences-system.png"),
    icon!("about", "tango16/dialog-information.png"),
    icon!("edit", "tango16/accessories-text-editor.png"),
    icon!("folder", "tango16/folder.png"),
    icon!("missing", "tango16/image-missing.png"),
    icon!("dialog-information", "tango22/dialog-information-32.png"),
    icon!("dialog-warning", "tango22/dialog-warning-32.png"),
    icon!("dialog-error", "tango22/dialog-error-32.png"),
    icon!("dialog-question", "tango22/dialog-information-32.png"),
];

pub struct Icons {
    map: HashMap<&'static str, TextureHandle>,
    /// What the icons were made for (see `key_for`).
    pub key: String,
}

pub fn decode_png(bytes: &[u8]) -> Option<ColorImage> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, img.as_raw()))
}

impl Icons {
    /// The icons of the current theme.
    pub fn load(ctx: &Context) -> Self {
        let t = crate::theme::current();
        let mut map = HashMap::new();
        for (name, bytes) in ICONS {
            if let Some(ci) = decode_png(bytes) {
                let tex = ctx.load_texture(format!("icon-{}", name), ci, TextureOptions::LINEAR);
                map.insert(*name, tex);
            }
        }
        // Drawn sets replace the Tango icons they have (sharp at any scale;
        // mipmaps keep them clean when shown smaller).
        let set = set_of(&t);
        if crate::iconart::SETS.contains(&set) {
            let px = (32.0 * ctx.pixels_per_point().max(1.0)).round() as u32;
            let opts = TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR };
            for name in crate::iconart::names() {
                if let Some(ci) = crate::iconart::render(name, set, &t.look, px) {
                    map.insert(name, ctx.load_texture(format!("icon-{set}-{name}"), ci, opts));
                }
            }
        }
        Icons { map, key: key_for(&t, ctx.pixels_per_point()) }
    }

    pub fn get(&self, name: &str) -> Option<&TextureHandle> {
        self.map.get(name)
    }
}

/// The icon set of a theme ("tango", "linea", "vineta").
pub fn set_of(t: &crate::theme::Theme) -> &str {
    if t.icons.is_empty() { crate::iconart::default_set(&t.look) } else { t.icons.as_str() }
}

/// The icons depend on the set, the colours of the theme and the scale.
pub fn key_for(t: &crate::theme::Theme, ppp: f32) -> String {
    let l = &t.look;
    format!("{}|{:?}|{:?}|{:?}|{}", set_of(t), l.fg, l.base, l.accent, ppp.max(1.0))
}

/// The application icon for the OS window.
pub fn app_icon_data() -> egui::IconData {
    let bytes = include_bytes!("../assets/icons/comix/app48.png");
    let img = image::load_from_memory(bytes).map(|i| i.to_rgba8()).unwrap_or_default();
    egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() }
}

/// Render comix.svg (for the About dialog).
pub fn render_logo_svg(size: u32) -> Option<ColorImage> {
    let data = include_bytes!("../assets/icons/comix/comix.svg");
    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(data, &opt, &resvg::usvg::Resolvers::default()).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size)?;
    let ts = tree.size();
    let scale = size as f32 / ts.width().max(ts.height());
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    Some(ColorImage::from_rgba_premultiplied([size as usize, size as usize], pixmap.data()))
}
