//! gtk.rs - A small GTK+ 2 / Clearlooks look-alike widget kit painted with
//! egui, so Comix keeps the exact look of 2009 on any OS (with HiDPI).
//!
//! Since 5.3 every widget asks the current theme (`theme.rs`) how to paint
//! itself: Clearlooks as in 2009, flat, or inked like a comic book.

use crate::theme::{self, Look, Style};
use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontFamily, FontId, Mesh, Painter, Pos2, Rect, Response, Sense,
    Shape, Stroke, StrokeKind, TextureHandle, Ui, Vec2,
};

// --------------------------------------------------------------------------
// Palette of the current theme
// --------------------------------------------------------------------------

pub fn look() -> Look {
    theme::look()
}
pub fn style() -> Style {
    look().style
}
pub fn bg() -> Color32 {
    look().bg
}
pub fn fg() -> Color32 {
    look().fg
}
pub fn base() -> Color32 {
    look().base
}
pub fn text_col() -> Color32 {
    look().text
}
pub fn sel_bg() -> Color32 {
    look().sel_bg
}
pub fn sel_fg() -> Color32 {
    look().sel_fg
}
pub fn ink() -> Color32 {
    look().ink
}
pub fn accent() -> Color32 {
    look().accent
}
pub fn tooltip_bg() -> Color32 {
    look().tooltip_bg
}
pub fn info_bg() -> Color32 {
    look().info_bg
}
pub fn info_border() -> Color32 {
    look().info_border
}
pub fn font_size() -> f32 {
    look().font_size
}

/// Light line of the Clearlooks relief (white on light themes).
fn hi() -> Color32 {
    let l = look();
    if l.is_dark() { shade(l.bg, 1.35) } else { Color32::WHITE }
}

/// Mix of two colours (t = 0 gives <a>).
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    lerp_col(a, b, t)
}

/// Clearlooks-style shade: scale lightness (and saturation) of a colour.
pub fn shade(c: Color32, k: f32) -> Color32 {
    let (r, g, b) = (c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let mut l = (max + min) / 2.0;
    let mut s = if max == min {
        0.0
    } else if l <= 0.5 {
        (max - min) / (max + min)
    } else {
        (max - min) / (2.0 - max - min)
    };
    let h = if max == min {
        0.0
    } else {
        let d = max - min;
        let mut h = if r == max {
            (g - b) / d
        } else if g == max {
            2.0 + (b - r) / d
        } else {
            4.0 + (r - g) / d
        };
        h *= 60.0;
        if h < 0.0 {
            h += 360.0;
        }
        h
    };
    l = (l * k).clamp(0.0, 1.0);
    s = (s * k).clamp(0.0, 1.0);
    let (r, g, b) = hls_to_rgb(h, l, s);
    Color32::from_rgb((r * 255.0).round() as u8, (g * 255.0).round() as u8, (b * 255.0).round() as u8)
}

/// A shade for a gradient: scaled by the depth of the theme, and turned
/// around on dark themes so the light still comes from the top.
fn gshade(c: Color32, k: f32) -> Color32 {
    let l = look();
    shade(c, 1.0 + (k - 1.0) * l.depth)
}

fn hls_to_rgb(h: f32, l: f32, s: f32) -> (f32, f32, f32) {
    if s == 0.0 {
        return (l, l, l);
    }
    let m2 = if l <= 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let m1 = 2.0 * l - m2;
    let f = |mut hue: f32| {
        hue = hue.rem_euclid(360.0);
        if hue < 60.0 {
            m1 + (m2 - m1) * hue / 60.0
        } else if hue < 180.0 {
            m2
        } else if hue < 240.0 {
            m1 + (m2 - m1) * (240.0 - hue) / 60.0
        } else {
            m1
        }
    };
    (f(h + 120.0), f(h), f(h - 120.0))
}

pub fn font() -> FontId {
    FontId::new(font_size(), FontFamily::Proportional)
}
pub fn font_bold() -> FontId {
    FontId::new(font_size(), FontFamily::Name("Bold".into()))
}
pub fn font_italic() -> FontId {
    FontId::new(font_size(), FontFamily::Name("Italic".into()))
}
pub fn font_small() -> FontId {
    FontId::new(font_size() * 0.84, FontFamily::Proportional)
}
pub fn font_mono() -> FontId {
    FontId::new(font_size() * 0.9, FontFamily::Monospace)
}
pub fn font_sized(size: f32, bold: bool) -> FontId {
    FontId::new(size, if bold { FontFamily::Name("Bold".into()) } else { FontFamily::Proportional })
}
/// Display face for headings (Bangers in the comic theme).
pub fn font_heading(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Heading".into()))
}

/// Font of section headers in dialogs.
pub fn font_section() -> FontId {
    match style() {
        Style::Comic => font_heading(font_size() + 3.0),
        _ => font_bold(),
    }
}

pub fn insensitive_fg() -> Color32 {
    let l = look();
    match l.style {
        Style::Gtk if !l.is_dark() => shade(l.bg, 0.62),
        _ => mix(l.bg, l.fg, 0.42),
    }
}

// --------------------------------------------------------------------------
// Primitive painting
// --------------------------------------------------------------------------

fn lerp_col(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()), m(a.a(), b.a()))
}

fn cr(radius: f32) -> CornerRadius {
    CornerRadius::same(radius.clamp(0.0, 255.0) as u8)
}

/// Rounded rectangle path (convex polygon).
fn rounded_points(r: Rect, radius: f32) -> Vec<Pos2> {
    let rad = radius.min(r.width() / 2.0).min(r.height() / 2.0).max(0.0);
    if rad < 0.5 {
        return vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    }
    let mut pts = Vec::new();
    let corners = [
        (pos2(r.right() - rad, r.top() + rad), -90.0f32),
        (pos2(r.right() - rad, r.bottom() - rad), 0.0),
        (pos2(r.left() + rad, r.bottom() - rad), 90.0),
        (pos2(r.left() + rad, r.top() + rad), 180.0),
    ];
    for (c, start) in corners {
        for i in 0..=4 {
            let a = (start + i as f32 * 22.5).to_radians();
            pts.push(pos2(c.x + rad * a.cos(), c.y + rad * a.sin()));
        }
    }
    pts
}

/// Vertical gradient fill of a (rounded) rectangle.
pub fn grad_rect(p: &Painter, r: Rect, radius: f32, top: Color32, bot: Color32) {
    if r.width() <= 0.0 || r.height() <= 0.0 {
        return;
    }
    let pts = rounded_points(r, radius);
    let mut mesh = Mesh::default();
    let h = r.height().max(1.0);
    let center = r.center();
    mesh.colored_vertex(center, lerp_col(top, bot, 0.5));
    for pt in &pts {
        mesh.colored_vertex(*pt, lerp_col(top, bot, (pt.y - r.top()) / h));
    }
    let n = pts.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    p.add(Shape::mesh(mesh));
}

pub fn fill(p: &Painter, r: Rect, c: Color32) {
    p.rect_filled(r, CornerRadius::ZERO, c);
}

pub fn border(p: &Painter, r: Rect, radius: f32, c: Color32) {
    p.rect_stroke(r.shrink(0.5), cr(radius), Stroke::new(1.0, c), StrokeKind::Middle);
}

/// A border <w> points wide, drawn inside <r>.
pub fn border_w(p: &Painter, r: Rect, radius: f32, w: f32, c: Color32) {
    p.rect_stroke(r, cr(radius), Stroke::new(w, c), StrokeKind::Inside);
}

pub fn hline(p: &Painter, x0: f32, x1: f32, y: f32, c: Color32) {
    p.line_segment([pos2(x0, y + 0.5), pos2(x1, y + 0.5)], Stroke::new(1.0, c));
}

pub fn vline(p: &Painter, x: f32, y0: f32, y1: f32, c: Color32) {
    p.line_segment([pos2(x + 0.5, y0), pos2(x + 0.5, y1)], Stroke::new(1.0, c));
}

/// Halftone dots over <r> (comic style), clipped to it.
pub fn halftone(p: &Painter, r: Rect, c: Color32, step: f32, rad: f32) {
    let p = p.with_clip_rect(r.intersect(p.clip_rect()));
    let mut y = r.top() + step / 2.0;
    let mut row = 0;
    while y < r.bottom() + step {
        let mut x = r.left() + if row % 2 == 1 { step / 2.0 } else { 0.0 };
        while x < r.right() + step {
            p.circle_filled(pos2(x, y), rad, c);
            x += step;
        }
        y += step * 0.866;
        row += 1;
    }
}

/// An inked box: hard shadow, fill and black line (comic style). The shadow
/// stays inside <r>; returns the rectangle of the box itself.
pub fn ink_box(p: &Painter, r: Rect, fillc: Color32, shadow: f32) -> Rect {
    let l = look();
    let body = Rect::from_min_max(r.min, r.max - vec2(shadow, shadow));
    if shadow > 0.0 {
        p.rect_filled(body.translate(vec2(shadow, shadow)), CornerRadius::ZERO, l.ink);
    }
    p.rect_filled(body, cr(l.radius), fillc);
    border_w(p, body, l.radius, l.line, l.ink);
    body
}

/// Etched horizontal separator (dark line + light line).
pub fn hsep(p: &Painter, x0: f32, x1: f32, y: f32) {
    let l = look();
    match l.style {
        Style::Gtk => {
            hline(p, x0, x1, y, shade(l.bg, 0.78));
            hline(p, x0, x1, y + 1.0, hi());
        }
        Style::Flat => hline(p, x0, x1, y, l.ink),
        Style::Comic => {
            p.line_segment([pos2(x0, y + 1.0), pos2(x1, y + 1.0)], Stroke::new(l.line, l.ink));
        }
    }
}

pub fn vsep(p: &Painter, x: f32, y0: f32, y1: f32) {
    let l = look();
    match l.style {
        Style::Gtk => {
            vline(p, x, y0, y1, shade(l.bg, 0.78));
            vline(p, x + 1.0, y0, y1, hi());
        }
        Style::Flat => vline(p, x, y0, y1, l.ink),
        Style::Comic => {
            p.line_segment([pos2(x + 1.0, y0), pos2(x + 1.0, y1)], Stroke::new(l.line, l.ink));
        }
    }
}

/// GTK "shadow in" frame (scrolled windows, entries).
pub fn shadow_in(p: &Painter, r: Rect) {
    let l = look();
    match l.style {
        Style::Gtk => border(p, r, 0.0, shade(l.bg, 0.62)),
        Style::Flat => border(p, r, 0.0, l.ink),
        Style::Comic => border_w(p, r, 0.0, l.line, l.ink),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

/// Filled arrow (GTK2 Clearlooks style "arrow" glyph).
pub fn arrow(p: &Painter, center: Pos2, size: f32, dir: Dir, c: Color32) {
    let s = size / 2.0;
    let pts = match dir {
        Dir::Up => vec![pos2(center.x - s, center.y + s / 2.0), pos2(center.x + s, center.y + s / 2.0), pos2(center.x, center.y - s / 2.0)],
        Dir::Down => vec![pos2(center.x - s, center.y - s / 2.0), pos2(center.x + s, center.y - s / 2.0), pos2(center.x, center.y + s / 2.0)],
        Dir::Left => vec![pos2(center.x + s / 2.0, center.y - s), pos2(center.x + s / 2.0, center.y + s), pos2(center.x - s / 2.0, center.y)],
        Dir::Right => vec![pos2(center.x - s / 2.0, center.y - s), pos2(center.x - s / 2.0, center.y + s), pos2(center.x + s / 2.0, center.y)],
    };
    p.add(Shape::convex_polygon(pts, c, Stroke::NONE));
}

/// Colour of arrows on buttons.
pub fn arrow_col(sensitive: bool) -> Color32 {
    if sensitive { fg() } else { insensitive_fg() }
}

/// Text drawn like GTK insensitive labels (embossed) when !sensitive.
pub fn text(p: &Painter, pos: Pos2, align: Align2, s: &str, f: FontId, c: Color32, sensitive: bool) -> Rect {
    if sensitive {
        p.text(pos, align, s, f, c)
    } else {
        let l = look();
        if l.style == Style::Gtk && !l.is_dark() {
            p.text(pos + vec2(1.0, 1.0), align, s, f.clone(), Color32::WHITE);
        }
        p.text(pos, align, s, f, insensitive_fg())
    }
}

pub fn text_width(ui: &Ui, s: &str, f: FontId) -> f32 {
    ui.painter().layout_no_wrap(s.to_string(), f, Color32::BLACK).size().x
}

pub fn text_width_ctx(ctx: &egui::Context, s: &str, f: FontId) -> f32 {
    ctx.fonts_mut(|fo| fo.layout_no_wrap(s.to_string(), f, Color32::BLACK).size().x)
}

/// Elide text in the middle so it fits <max_w>.
pub fn ellipsize_middle(ctx: &egui::Context, s: &str, f: &FontId, max_w: f32) -> String {
    if text_width_ctx(ctx, s, f.clone()) <= max_w {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    let mut keep = chars.len();
    while keep > 2 {
        keep -= 1;
        let a = keep / 2;
        let b = keep - a;
        let cand: String = chars[..a].iter().chain(['\u{2026}'].iter()).chain(chars[chars.len() - b..].iter()).collect();
        if text_width_ctx(ctx, &cand, f.clone()) <= max_w {
            return cand;
        }
    }
    "\u{2026}".into()
}

#[derive(Clone, Copy, Default)]
pub struct BtnState {
    pub hover: bool,
    pub pressed: bool,
    pub active: bool,
    pub sensitive: bool,
    pub focus: bool,
}

/// Button background in the style of the theme.
pub fn button_bg(p: &Painter, r: Rect, st: BtnState, radius: f32) {
    let l = look();
    match l.style {
        Style::Gtk => button_bg_gtk(p, r, st, radius, &l),
        Style::Flat => button_bg_flat(p, r, st, radius, &l),
        Style::Comic => button_bg_comic(p, r, st, &l),
    }
}

fn button_bg_gtk(p: &Painter, r: Rect, st: BtnState, radius: f32, l: &Look) {
    let base = l.bg;
    let r_in = r.shrink(1.0);
    if !st.sensitive {
        grad_rect(p, r_in, radius, gshade(base, 1.02), gshade(base, 0.98));
        border(p, r, radius, shade(base, 0.8));
        return;
    }
    if st.pressed || st.active {
        grad_rect(p, r_in, radius, gshade(base, 0.82), gshade(base, 0.92));
        border(p, r, radius, shade(base, 0.55));
        hline(p, r.left() + 2.0, r.right() - 2.0, r.top() + 1.0, gshade(base, 0.74));
    } else {
        let (t, b) = if st.hover { (gshade(base, 1.1), gshade(base, 1.0)) } else { (gshade(base, 1.06), gshade(base, 0.93)) };
        grad_rect(p, r_in, radius, t, b);
        border(p, r, radius, shade(base, 0.58));
        if l.depth > 0.0 {
            hline(p, r.left() + 2.0, r.right() - 2.0, r.top() + 1.0, Color32::from_white_alpha((170.0 * l.depth.min(1.0)) as u8));
        }
    }
    if st.focus {
        p.rect_stroke(r.shrink(3.0), CornerRadius::same(1), Stroke::new(1.0, shade(l.sel_bg, 0.85)), StrokeKind::Middle);
    }
}

fn button_bg_flat(p: &Painter, r: Rect, st: BtnState, radius: f32, l: &Look) {
    let rad = if radius > 0.0 { l.radius } else { 0.0 };
    let (fillc, line) = if !st.sensitive {
        (mix(l.base, l.bg, 0.6), mix(l.ink, l.bg, 0.5))
    } else if st.pressed {
        (mix(l.base, l.ink, 0.45), mix(l.ink, l.fg, 0.3))
    } else if st.active {
        (mix(l.base, l.accent, 0.2), l.accent)
    } else if st.hover {
        (mix(l.base, l.ink, 0.22), mix(l.ink, l.fg, 0.25))
    } else {
        (l.base, l.ink)
    };
    p.rect_filled(r, cr(rad), fillc);
    border(p, r, rad, line);
    if st.focus {
        p.rect_stroke(r.expand(1.0), cr(rad + 1.0), Stroke::new(2.0, l.accent.gamma_multiply(0.5)), StrokeKind::Middle);
    }
}

fn button_bg_comic(p: &Painter, r: Rect, st: BtnState, l: &Look) {
    // Small buttons (scrollbar and spin steppers) have no shadow.
    let s = if r.width() < 22.0 || r.height() < 20.0 { 0.0 } else { l.shadow };
    if !st.sensitive {
        let body = Rect::from_min_max(r.min, r.max - vec2(s, s));
        p.rect_filled(body, cr(l.radius), l.base);
        border_w(p, body, l.radius, l.line, mix(l.ink, l.base, 0.6));
        return;
    }
    if st.pressed {
        // Pushed into the page: the button sits where its shadow was.
        let body = Rect::from_min_max(r.min + vec2(s, s), r.max);
        p.rect_filled(body, cr(l.radius), l.sel_bg);
        halftone(p, body.shrink(l.line), shade(l.sel_bg, 0.78), 5.0, 1.1);
        border_w(p, body, l.radius, l.line, l.ink);
        return;
    }
    let fillc = if st.active { l.sel_bg } else if st.hover { mix(l.base, l.sel_bg, 0.45) } else { l.base };
    let body = ink_box(p, r, fillc, s);
    if st.active && l.halftone {
        halftone(p, body.shrink(l.line), shade(l.sel_bg, 0.8), 5.0, 1.1);
        border_w(p, body, l.radius, l.line, l.ink);
    }
    if st.focus {
        p.rect_stroke(body.shrink(l.line + 2.0), CornerRadius::ZERO, Stroke::new(1.5, l.accent), StrokeKind::Middle);
    }
}

/// Selected-row / prelight menu item background (Clearlooks "selected").
pub fn selected_bg(p: &Painter, r: Rect, radius: f32) {
    let l = look();
    match l.style {
        Style::Gtk => {
            grad_rect(p, r, radius, gshade(l.sel_bg, 1.08), gshade(l.sel_bg, 0.92));
            border(p, r, radius, shade(l.sel_bg, 0.82));
        }
        Style::Flat => {
            p.rect_filled(r, cr(if radius > 0.0 { (l.radius - 1.0).max(radius) } else { 0.0 }), l.sel_bg);
        }
        Style::Comic => {
            p.rect_filled(r, CornerRadius::ZERO, l.sel_bg);
            border_w(p, r, 0.0, l.line, l.ink);
        }
    }
}

/// Background of the selected row of a list (thumbnails, bookmarks...).
pub fn row_selected_bg(p: &Painter, r: Rect) {
    let l = look();
    match l.style {
        Style::Gtk => grad_rect(p, r, 0.0, gshade(l.sel_bg, 1.04), gshade(l.sel_bg, 0.94)),
        Style::Flat => fill(p, r, l.sel_bg),
        Style::Comic => {
            fill(p, r, l.sel_bg);
            if l.halftone {
                halftone(p, r, shade(l.sel_bg, 0.85), 6.0, 1.2);
            }
        }
    }
}

pub fn check_box(p: &Painter, r: Rect, checked: bool, sensitive: bool, hover: bool) {
    let l = look();
    let markc = if sensitive { l.text } else { insensitive_fg() };
    let tick = |p: &Painter, c: Color32, w: f32| {
        let (x, y, s) = (r.left(), r.top(), r.width());
        p.line(vec![pos2(x + s * 0.22, y + s * 0.5), pos2(x + s * 0.42, y + s * 0.72), pos2(x + s * 0.80, y + s * 0.26)], Stroke::new(w, c));
    };
    match l.style {
        Style::Gtk => {
            let fillc = if !sensitive { l.bg } else if hover { shade(l.base, 0.98) } else { l.base };
            p.rect_filled(r, CornerRadius::same(1), fillc);
            border(p, r, 1.0, if sensitive { shade(l.bg, 0.55) } else { shade(l.bg, 0.75) });
            hline(p, r.left() + 1.0, r.right() - 1.0, r.top() + 1.0, shade(l.bg, 0.9));
            if checked {
                tick(p, markc, 2.0);
            }
        }
        Style::Flat => {
            let rad = 3.0_f32.min(l.radius);
            if checked && sensitive {
                p.rect_filled(r, cr(rad), l.accent);
                tick(p, l.accent_fg, 2.0);
            } else {
                p.rect_filled(r, cr(rad), if sensitive { l.base } else { l.bg });
                border(p, r, rad, if hover && sensitive { l.accent } else { mix(l.ink, l.fg, 0.25) });
                if checked {
                    tick(p, markc, 2.0);
                }
            }
        }
        Style::Comic => {
            let rr = r.expand(1.0);
            p.rect_filled(rr, CornerRadius::ZERO, if hover && sensitive { mix(l.base, l.sel_bg, 0.45) } else { l.base });
            border_w(p, rr, 0.0, l.line, if sensitive { l.ink } else { mix(l.ink, l.base, 0.6) });
            if checked {
                tick(p, if sensitive { l.accent } else { insensitive_fg() }, 3.0);
            }
        }
    }
}

pub fn radio_dot(p: &Painter, r: Rect, on: bool, sensitive: bool, hover: bool) {
    let l = look();
    let c = r.center();
    let rad = r.width() / 2.0;
    match l.style {
        Style::Gtk => {
            let fillc = if !sensitive { l.bg } else if hover { shade(l.base, 0.98) } else { l.base };
            p.circle(c, rad - 0.5, fillc, Stroke::new(1.0, if sensitive { shade(l.bg, 0.55) } else { shade(l.bg, 0.75) }));
            if on {
                p.circle_filled(c, rad * 0.4, if sensitive { l.text } else { insensitive_fg() });
            }
        }
        Style::Flat => {
            let ring = if on && sensitive { l.accent } else if hover && sensitive { l.accent } else { mix(l.ink, l.fg, 0.25) };
            p.circle(c, rad - 0.5, if sensitive { l.base } else { l.bg }, Stroke::new(if on { 1.5 } else { 1.0 }, ring));
            if on {
                p.circle_filled(c, rad * 0.45, if sensitive { l.accent } else { insensitive_fg() });
            }
        }
        Style::Comic => {
            p.circle(c, rad, if hover && sensitive { mix(l.base, l.sel_bg, 0.45) } else { l.base }, Stroke::new(l.line, l.ink));
            if on {
                p.circle_filled(c, rad * 0.45, if sensitive { l.accent } else { insensitive_fg() });
            }
        }
    }
}

pub fn progress_bar(p: &Painter, r: Rect, frac: f32) {
    let l = look();
    let w = (r.width() - 2.0) * frac.clamp(0.0, 1.0);
    let fr = Rect::from_min_size(r.min + vec2(1.0, 1.0), vec2(w, r.height() - 2.0));
    match l.style {
        Style::Gtk => {
            p.rect_filled(r, CornerRadius::same(2), shade(l.bg, 0.92));
            border(p, r, 2.0, shade(l.bg, 0.62));
            if w > 1.0 {
                selected_bg(p, fr, 1.0);
            }
        }
        Style::Flat => {
            p.rect_filled(r, cr(r.height() / 2.0), mix(l.bg, l.ink, 0.7));
            if w > 1.0 {
                p.rect_filled(Rect::from_min_size(r.min, vec2(w + 2.0, r.height())), cr(r.height() / 2.0), l.accent);
            }
        }
        Style::Comic => {
            p.rect_filled(r, CornerRadius::ZERO, l.base);
            if w > 1.0 {
                fill(p, fr, l.sel_bg);
                halftone(p, fr, shade(l.sel_bg, 0.8), 5.0, 1.1);
            }
            border_w(p, r, 0.0, l.line, l.ink);
        }
    }
}

/// Resize grip in the bottom-right corner of a statusbar.
pub fn resize_grip(p: &Painter, r: Rect) {
    let l = look();
    let (dark, light) = match l.style {
        Style::Gtk => (shade(l.bg, 0.6), Some(hi())),
        Style::Flat => (mix(l.bg, l.fg, 0.35), None),
        Style::Comic => (l.ink, None),
    };
    for i in 0..3 {
        let o = 4.0 * i as f32 + 3.0;
        let a = pos2(r.right() - o, r.bottom() - 2.0);
        let b = pos2(r.right() - 2.0, r.bottom() - o);
        p.line_segment([a, b], Stroke::new(1.0, dark));
        if let Some(lc) = light {
            p.line_segment([a + vec2(1.0, 0.0), b + vec2(0.0, 1.0)], Stroke::new(1.0, lc));
        }
    }
}

/// The bars of the main window.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Bar {
    Menu,
    Tool,
    Status,
}

/// Background of a bar of the main window.
pub fn bar_bg(p: &Painter, r: Rect, bar: Bar) {
    let l = look();
    match (l.style, bar) {
        (Style::Gtk, Bar::Menu) => {
            grad_rect(p, r, 0.0, gshade(l.bg, 1.02), gshade(l.bg, 0.94));
            hline(p, r.left(), r.right(), r.bottom() - 1.0, shade(l.bg, 0.75));
        }
        (Style::Gtk, Bar::Tool) => {
            grad_rect(p, r, 0.0, gshade(l.bg, 1.0), gshade(l.bg, 0.93));
            hline(p, r.left(), r.right(), r.bottom() - 1.0, shade(l.bg, 0.75));
        }
        (Style::Gtk, Bar::Status) => {
            fill(p, r, l.bg);
            hline(p, r.left(), r.right(), r.top(), hi());
        }
        (Style::Flat, Bar::Menu) => fill(p, r, l.bg),
        (Style::Flat, Bar::Tool) => {
            fill(p, r, l.bg);
            hline(p, r.left(), r.right(), r.bottom() - 1.0, l.ink);
        }
        (Style::Flat, Bar::Status) => {
            fill(p, r, l.bg);
            hline(p, r.left(), r.right(), r.top(), l.ink);
        }
        // The masthead of a comic book.
        (Style::Comic, Bar::Menu) => {
            fill(p, r, l.accent);
            p.line_segment([pos2(r.left(), r.bottom() - l.line / 2.0), pos2(r.right(), r.bottom() - l.line / 2.0)], Stroke::new(l.line, l.ink));
        }
        (Style::Comic, Bar::Tool) => {
            fill(p, r, l.base);
            if l.halftone {
                halftone(p, r, mix(l.base, l.viewer_bg, 0.28), 7.0, 1.6);
            }
            p.line_segment([pos2(r.left(), r.bottom() - l.line / 2.0), pos2(r.right(), r.bottom() - l.line / 2.0)], Stroke::new(l.line, l.ink));
        }
        // A caption box along the bottom.
        (Style::Comic, Bar::Status) => {
            fill(p, r, l.info_bg);
            p.line_segment([pos2(r.left(), r.top() + l.line / 2.0), pos2(r.right(), r.top() + l.line / 2.0)], Stroke::new(l.line, l.ink));
        }
    }
}

/// Text colour on a bar.
pub fn bar_fg(bar: Bar) -> Color32 {
    let l = look();
    match (l.style, bar) {
        (Style::Comic, Bar::Menu) => l.accent_fg,
        _ => l.fg,
    }
}

/// Font of the titles of the menubar.
pub fn menubar_font() -> FontId {
    match style() {
        Style::Comic => font_heading(font_size() + 3.0),
        _ => font(),
    }
}

/// Background of a popup menu; returns the area for the items.
pub fn popup_bg(p: &Painter, r: Rect) -> Rect {
    let l = look();
    match l.style {
        Style::Gtk => {
            p.rect_filled(r, CornerRadius::ZERO, shade(l.bg, 1.04));
            border(p, r, 0.0, shade(l.bg, 0.55));
            r
        }
        Style::Flat => {
            p.rect_filled(r.translate(vec2(0.0, 2.0)).expand(1.0), cr(l.radius + 1.0), Color32::from_black_alpha(28));
            p.rect_filled(r, cr(l.radius), l.base);
            border(p, r, l.radius, l.ink);
            r
        }
        Style::Comic => ink_box(p, r, l.base, l.shadow),
    }
}


// --------------------------------------------------------------------------
// Comic book pieces: lettering, stamps, bursts, balloons, halftone
// --------------------------------------------------------------------------

fn rot(v: Vec2, a: f32) -> Vec2 {
    vec2(v.x * a.cos() - v.y * a.sin(), v.x * a.sin() + v.y * a.cos())
}

/// Text with an ink outline, like the lettering of a cover.
#[allow(clippy::too_many_arguments)]
pub fn outlined_text(p: &Painter, pos: Pos2, align: Align2, s: &str, f: FontId, fillc: Color32, outline: Color32, w: f32) -> Rect {
    for k in 0..16 {
        let a = k as f32 * std::f32::consts::TAU / 16.0;
        p.text(pos + vec2(a.cos(), a.sin()) * w, align, s, f.clone(), outline);
    }
    p.text(pos, align, s, f, fillc)
}

/// A rubber stamp: framed text turned by <angle> radians around <center>.
pub fn stamp(p: &Painter, center: Pos2, s: &str, f: FontId, c: Color32, angle: f32) {
    let galley = p.layout_no_wrap(s.to_string(), f, c);
    let size = galley.size();
    let pad = vec2(5.0, 1.0);
    let half = size / 2.0 + pad;
    let corners: Vec<Pos2> = [vec2(-half.x, -half.y), vec2(half.x, -half.y), vec2(half.x, half.y), vec2(-half.x, half.y)].iter().map(|v| center + rot(*v, angle)).collect();
    p.add(Shape::convex_polygon(corners.clone(), Color32::from_white_alpha(150), Stroke::NONE));
    p.add(Shape::closed_line(corners, Stroke::new(2.0, c)));
    let origin = center + rot(-size / 2.0, angle);
    p.add(egui::epaint::TextShape::new(origin, galley, c).with_angle(angle));
}

/// A starburst (the "BAM!" shape) with <n> points.
pub fn starburst(p: &Painter, center: Pos2, r_out: f32, r_in: f32, n: usize, fillc: Color32, line: Stroke) {
    let pts: Vec<Pos2> = (0..n * 2)
        .map(|i| {
            let a = i as f32 * std::f32::consts::PI / n as f32 - std::f32::consts::FRAC_PI_2;
            let r = if i % 2 == 0 { r_out } else { r_in };
            center + vec2(a.cos(), a.sin()) * r
        })
        .collect();
    // Not convex: a fan from the centre.
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, fillc);
    for q in &pts {
        mesh.colored_vertex(*q, fillc);
    }
    let m = pts.len() as u32;
    for i in 0..m {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % m);
    }
    p.add(Shape::mesh(mesh));
    p.add(Shape::closed_line(pts, line));
}

/// The shapes of a speech balloon around <body> with its tail pointing at
/// <tail>: rounded body, ink line, tail joined without a seam.
pub fn balloon_shapes(body: Rect, tail: Pos2, fillc: Color32, ink: Color32, line: f32) -> Vec<Shape> {
    let rad = (body.height() / 2.0).min(18.0);
    let mut out = Vec::new();
    // Where the tail leaves the body: the nearest point of its lower or
    // left edge, kept away from the rounded corners.
    let below = tail.y > body.bottom();
    let (a, b) = if below {
        let x = tail.x.clamp(body.left() + rad + 4.0, body.right() - rad - 18.0);
        (pos2(x, body.bottom() - 1.0), pos2(x + 14.0, body.bottom() - 1.0))
    } else {
        let y = tail.y.clamp(body.top() + rad * 0.6, body.bottom() - rad * 0.6 - 12.0);
        (pos2(body.left() + 1.0, y), pos2(body.left() + 1.0, y + 12.0))
    };
    out.push(Shape::convex_polygon(vec![a, b, tail], ink, Stroke::NONE));
    out.push(Shape::rect_filled(body.expand(line), cr(rad + line), ink));
    out.push(Shape::rect_filled(body, cr(rad), fillc));
    // The inside of the tail, over the line of the body.
    let inset = |q: Pos2| q + (tail - q).normalized() * 0.0;
    let ia = inset(a) + if below { vec2(line, -line) } else { vec2(line, line) };
    let ib = inset(b) + if below { vec2(-line * 0.6, -line) } else { vec2(line, -line * 0.6) };
    let it = tail + (body.center() - tail).normalized() * (line * 2.2);
    out.push(Shape::convex_polygon(vec![ia, ib, it], fillc, Stroke::NONE));
    out
}

/// Background behind the pages: plain, or halftone dots in the comic style.
pub fn viewer_bg(p: &Painter, area: Rect, c: Color32) {
    let l = look();
    fill(p, area, c);
    if l.style != Style::Comic || !l.halftone {
        return;
    }
    let dot = if theme::luma(c) > 0.5 { shade(c, 0.84) } else { shade(c, 1.18) };
    let tile = 18.0;
    let ctx = p.ctx();
    let px = (tile * ctx.pixels_per_point().max(1.0) * 2.0).round() as usize;
    let key = egui::Id::unique(("comix-halftone", c.to_array(), dot.to_array(), px));
    let tex = match ctx.data(|d| d.get_temp::<TextureHandle>(key)) {
        Some(t) => t,
        None => {
            let mut img = egui::ColorImage::filled([px, px], c);
            let r = px as f32 * 0.16;
            let centres = [(0.25, 0.25), (0.75, 0.75)];
            for y in 0..px {
                for x in 0..px {
                    let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                    let mut cov: f32 = 0.0;
                    for (cx, cy) in centres {
                        let (cx, cy) = (cx * px as f32, cy * px as f32);
                        let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
                        cov = cov.max((r - d + 0.5).clamp(0.0, 1.0));
                    }
                    if cov > 0.0 {
                        img[(x, y)] = lerp_col(c, dot, cov);
                    }
                }
            }
            let t = ctx.load_texture("comix-halftone", img, egui::TextureOptions::LINEAR);
            ctx.data_mut(|d| d.insert_temp(key, t.clone()));
            t
        }
    };
    // One quad per tile (texture repeat is not available everywhere).
    let p = p.with_clip_rect(area.intersect(p.clip_rect()));
    let mut mesh = Mesh::with_texture(tex.id());
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let x0 = (area.left() / tile).floor() * tile;
    let y0 = (area.top() / tile).floor() * tile;
    let mut y = y0;
    while y < area.bottom() {
        let mut x = x0;
        while x < area.right() {
            mesh.add_rect_with_uv(Rect::from_min_size(pos2(x, y), vec2(tile, tile)), uv, Color32::WHITE);
            x += tile;
        }
        y += tile;
    }
    p.add(Shape::mesh(mesh));
}
// --------------------------------------------------------------------------
// Scrollbar (Clearlooks: blue slider, stepper buttons with arrows)
// --------------------------------------------------------------------------
pub const SCROLLBAR_W: f32 = 15.0;

/// A Clearlooks scrollbar in <rect>. <value> is in [0, upper - page].
/// Returns true if the value changed.
pub fn scrollbar(ui: &mut Ui, id: egui::Id, rect: Rect, vertical: bool, value: &mut f32, upper: f32, page: f32, step: f32) -> bool {
    let l = look();
    let p = ui.painter_at(rect);
    let old = *value;
    let max_v = (upper - page).max(0.0);
    let len = if vertical { rect.height() } else { rect.width() };
    let thick = if vertical { rect.width() } else { rect.height() };
    // Flat scrollbars have no stepper buttons.
    let stepper = if l.style == Style::Flat { 0.0 } else { thick.min(len / 3.0) };
    // Trough
    match l.style {
        Style::Gtk => {
            fill(&p, rect, shade(l.bg, 0.92));
            border(&p, rect, 0.0, shade(l.bg, 0.7));
        }
        Style::Flat => fill(&p, rect, l.bg),
        Style::Comic => {
            fill(&p, rect, l.base);
            border_w(&p, rect, 0.0, l.line, l.ink);
        }
    }
    let (s1, s2, trough) = if vertical {
        (
            Rect::from_min_size(rect.min, vec2(thick, stepper)),
            Rect::from_min_size(pos2(rect.left(), rect.bottom() - stepper), vec2(thick, stepper)),
            Rect::from_min_max(pos2(rect.left(), rect.top() + stepper), pos2(rect.right(), rect.bottom() - stepper)),
        )
    } else {
        (
            Rect::from_min_size(rect.min, vec2(stepper, thick)),
            Rect::from_min_size(pos2(rect.right() - stepper, rect.top()), vec2(stepper, thick)),
            Rect::from_min_max(pos2(rect.left() + stepper, rect.top()), pos2(rect.right() - stepper, rect.bottom())),
        )
    };
    let tlen = if vertical { trough.height() } else { trough.width() };
    let sens = max_v > 0.0;
    // Steppers
    if stepper > 0.0 {
        for (i, sr) in [s1, s2].iter().enumerate() {
            let resp = ui.interact(*sr, id.with(("step", i)), Sense::click_and_drag());
            let st = BtnState { hover: resp.hovered(), pressed: resp.is_pointer_button_down_on(), sensitive: sens, ..Default::default() };
            button_bg(&p, *sr, st, 0.0);
            let d = match (vertical, i) {
                (true, 0) => Dir::Up,
                (true, _) => Dir::Down,
                (false, 0) => Dir::Left,
                (false, _) => Dir::Right,
            };
            arrow(&p, sr.center(), 7.0, d, arrow_col(sens));
            if sens && (resp.clicked() || (resp.is_pointer_button_down_on() && ui.input(|i| i.pointer.press_start_time().map(|t| i.time - t > 0.4).unwrap_or(false)))) {
                *value += if i == 0 { -step } else { step };
                ui.ctx().request_repaint();
            }
        }
    }
    // Slider
    let frac_page = if upper > 0.0 { (page / upper).clamp(0.0, 1.0) } else { 1.0 };
    let slen = (tlen * frac_page).max(18.0).min(tlen);
    let spos = if max_v > 0.0 { (*value / max_v).clamp(0.0, 1.0) * (tlen - slen) } else { 0.0 };
    let slider = if vertical {
        Rect::from_min_size(pos2(trough.left(), trough.top() + spos), vec2(thick, slen))
    } else {
        Rect::from_min_size(pos2(trough.left() + spos, trough.top()), vec2(slen, thick))
    };
    let tr = ui.interact(trough, id.with("trough"), Sense::click_and_drag());
    if sens {
        if tr.drag_started() {
            if let Some(pos) = tr.interact_pointer_pos() {
                let along = if vertical { pos.y - slider.top() } else { pos.x - slider.left() };
                let grab = if (0.0..=slen).contains(&along) { along } else { slen / 2.0 };
                ui.ctx().data_mut(|d| d.insert_temp(id.with("grab"), grab));
            }
        }
        if tr.dragged() {
            if let Some(pos) = tr.interact_pointer_pos() {
                let grab: f32 = ui.ctx().data(|d| d.get_temp(id.with("grab"))).unwrap_or(slen / 2.0);
                let along = if vertical { pos.y - trough.top() } else { pos.x - trough.left() } - grab;
                if tlen - slen > 0.0 {
                    *value = (along / (tlen - slen)).clamp(0.0, 1.0) * max_v;
                }
            }
        } else if tr.clicked() {
            if let Some(pos) = tr.interact_pointer_pos() {
                let before = if vertical { pos.y < slider.top() } else { pos.x < slider.left() };
                *value += if before { -page } else { page };
            }
        }
        let hot = tr.hovered() && tr.hover_pos().map(|h| slider.contains(h)).unwrap_or(false) || tr.dragged();
        match l.style {
            Style::Gtk => scroll_slider_gtk(&p, slider, vertical, hot, &l),
            Style::Flat => {
                let r = slider.shrink(3.0);
                p.rect_filled(r, cr(r.width().min(r.height()) / 2.0), mix(l.bg, l.fg, if hot { 0.5 } else { 0.3 }));
            }
            Style::Comic => {
                let r = if vertical { slider.shrink2(vec2(0.0, 1.0)) } else { slider.shrink2(vec2(1.0, 0.0)) };
                p.rect_filled(r, CornerRadius::ZERO, if hot { shade(l.sel_bg, 1.08) } else { l.sel_bg });
                border_w(&p, r, 0.0, l.line, l.ink);
                let c = r.center();
                for k in -1..=1 {
                    let o = k as f32 * 3.5;
                    if vertical {
                        hline(&p, c.x - 3.0, c.x + 3.0, c.y + o - 0.5, l.ink);
                    } else {
                        vline(&p, c.x + o - 0.5, c.y - 3.0, c.y + 3.0, l.ink);
                    }
                }
            }
        }
    }
    *value = value.clamp(0.0, max_v);
    (*value - old).abs() > f32::EPSILON
}

fn scroll_slider_gtk(p: &Painter, slider: Rect, vertical: bool, hot: bool, l: &Look) {
    let sc = if hot { shade(l.sel_bg, 1.06) } else { l.sel_bg };
    if vertical {
        let mut m = Mesh::default();
        // Horizontal gradient for a vertical slider.
        let r = slider.shrink(1.0);
        let (a, b) = (gshade(sc, 1.1), gshade(sc, 0.92));
        let i0 = m.vertices.len() as u32;
        m.colored_vertex(r.left_top(), a);
        m.colored_vertex(r.right_top(), b);
        m.colored_vertex(r.right_bottom(), b);
        m.colored_vertex(r.left_bottom(), a);
        m.add_triangle(i0, i0 + 1, i0 + 2);
        m.add_triangle(i0, i0 + 2, i0 + 3);
        p.add(Shape::mesh(m));
    } else {
        grad_rect(p, slider.shrink(1.0), 0.0, gshade(sc, 1.1), gshade(sc, 0.92));
    }
    border(p, slider, 1.0, shade(l.sel_bg, 0.7));
    // Grip lines
    let c = slider.center();
    for k in -1..=1 {
        let o = k as f32 * 3.0;
        if vertical {
            hline(p, c.x - 3.0, c.x + 3.0, c.y + o - 0.5, shade(l.sel_bg, 0.7));
        } else {
            vline(p, c.x + o - 0.5, c.y - 3.0, c.y + 3.0, shade(l.sel_bg, 0.7));
        }
    }
}

// --------------------------------------------------------------------------
// Widgets
// --------------------------------------------------------------------------

pub fn label(ui: &mut Ui, s: &str) -> Response {
    styled_label(ui, s, font(), fg(), true)
}

pub fn label_sens(ui: &mut Ui, s: &str, sensitive: bool) -> Response {
    styled_label(ui, s, font(), fg(), sensitive)
}

pub fn bold_label(ui: &mut Ui, s: &str) -> Response {
    styled_label(ui, s, font_bold(), fg(), true)
}

/// Header of a group of settings.
pub fn section_label(ui: &mut Ui, s: &str) -> Response {
    styled_label(ui, s, font_section(), fg(), true)
}

pub fn italic_label(ui: &mut Ui, s: &str) -> Response {
    styled_label(ui, s, font_italic(), fg(), true)
}

pub fn styled_label(ui: &mut Ui, s: &str, f: FontId, c: Color32, sensitive: bool) -> Response {
    let galley = ui.painter().layout_no_wrap(s.to_string(), f.clone(), c);
    let (rect, resp) = ui.allocate_exact_size(galley.size(), Sense::hover());
    text(ui.painter(), rect.left_top(), Align2::LEFT_TOP, s, f, c, sensitive);
    resp
}

/// Wrapped label limited to <width>.
pub fn wrapped_label(ui: &mut Ui, s: &str, f: FontId, width: f32) -> Response {
    let c = fg();
    let galley = ui.painter().layout(s.to_string(), f, c, width);
    let (rect, resp) = ui.allocate_exact_size(galley.size(), Sense::hover());
    ui.painter().galley(rect.left_top(), galley, c);
    resp
}

/// GTK push button with optional icon. Min size 85x27 for dialog buttons
/// when <dialog> is true.
pub fn button(ui: &mut Ui, icon: Option<&TextureHandle>, label: &str, enabled: bool) -> Response {
    button_ex(ui, icon, label, enabled, true)
}

pub fn button_ex(ui: &mut Ui, icon: Option<&TextureHandle>, label: &str, enabled: bool, dialog: bool) -> Response {
    let l = look();
    let comic = l.style == Style::Comic;
    let bf = if comic { font_bold() } else { font() };
    let tw = if label.is_empty() { 0.0 } else { text_width(ui, label, bf.clone()) };
    let iw = if icon.is_some() { 16.0 + if label.is_empty() { 0.0 } else { 4.0 } } else { 0.0 };
    let extra = if comic { l.shadow } else { 0.0 };
    let w = (tw + iw + 20.0 + extra).max(if dialog { 85.0 } else { 0.0 });
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 27.0 + extra), if enabled { Sense::click() } else { Sense::hover() });
    let st = BtnState {
        hover: enabled && resp.hovered(),
        pressed: enabled && resp.is_pointer_button_down_on(),
        sensitive: enabled,
        focus: resp.has_focus(),
        ..Default::default()
    };
    let p = ui.painter();
    button_bg(p, rect, st, 3.0);
    // The face of the button (without the comic shadow), and where it moves
    // when pressed.
    let face = Rect::from_min_max(rect.min, rect.max - vec2(extra, extra));
    let off = if st.pressed { if comic { vec2(extra, extra) } else { vec2(1.0, 1.0) } } else { Vec2::ZERO };
    let content_w = tw + iw;
    let mut x = face.center().x - content_w / 2.0 + off.x;
    if let Some(ic) = icon {
        let r = Rect::from_min_size(pos2(x, face.center().y - 8.0 + off.y), vec2(16.0, 16.0));
        let tint = if enabled { Color32::WHITE } else { Color32::from_white_alpha(110) };
        p.image(ic.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
        x += iw;
    }
    if !label.is_empty() {
        let c = if st.pressed && comic { l.sel_fg } else { l.fg };
        text(p, pos2(x, face.center().y + off.y), Align2::LEFT_CENTER, label, bf, c, enabled);
    }
    resp
}

pub fn check(ui: &mut Ui, value: &mut bool, label: &str, enabled: bool) -> Response {
    let tw = text_width(ui, label, font());
    let (rect, mut resp) = ui.allocate_exact_size(vec2(13.0 + 6.0 + tw + 2.0, 18.0), if enabled { Sense::click() } else { Sense::hover() });
    if enabled && resp.clicked() {
        *value = !*value;
        resp.mark_changed();
    }
    let p = ui.painter();
    let br = Rect::from_min_size(pos2(rect.left(), rect.center().y - 6.5), vec2(13.0, 13.0));
    check_box(p, br, *value, enabled, resp.hovered());
    text(p, pos2(br.right() + 6.0, rect.center().y), Align2::LEFT_CENTER, label, font(), fg(), enabled);
    resp
}

pub fn radio(ui: &mut Ui, on: bool, label: &str, enabled: bool) -> Response {
    let tw = text_width(ui, label, font());
    let (rect, resp) = ui.allocate_exact_size(vec2(13.0 + 6.0 + tw + 2.0, 18.0), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let br = Rect::from_min_size(pos2(rect.left(), rect.center().y - 6.5), vec2(13.0, 13.0));
    radio_dot(p, br, on, enabled, resp.hovered());
    text(p, pos2(br.right() + 6.0, rect.center().y), Align2::LEFT_CENTER, label, font(), fg(), enabled);
    resp
}

fn entry_frame(p: &Painter, r: Rect, focused: bool, enabled: bool) {
    let l = look();
    match l.style {
        Style::Gtk => {
            p.rect_filled(r, CornerRadius::ZERO, if enabled { l.base } else { l.bg });
            border(p, r, 0.0, if focused { shade(l.sel_bg, 0.8) } else { shade(l.bg, 0.58) });
            hline(p, r.left() + 1.0, r.right() - 1.0, r.top() + 1.0, shade(l.bg, 0.88));
        }
        Style::Flat => {
            let rad = (l.radius - 2.0).max(0.0);
            p.rect_filled(r, cr(rad), if enabled { l.base } else { l.bg });
            if focused {
                p.rect_stroke(r.shrink(0.75), cr(rad), Stroke::new(1.5, l.accent), StrokeKind::Middle);
            } else {
                border(p, r, rad, mix(l.ink, l.fg, 0.12));
            }
        }
        Style::Comic => {
            p.rect_filled(r, CornerRadius::ZERO, if enabled { l.base } else { l.bg });
            border_w(p, r, 0.0, l.line, if focused { l.accent } else { l.ink });
        }
    }
}

/// Single line text entry. Returns the TextEdit response.
pub fn entry(ui: &mut Ui, id_salt: impl std::hash::Hash + std::fmt::Debug, text_buf: &mut String, width: f32) -> Response {
    entry_ex(ui, id_salt, text_buf, width, false)
}

/// Text entry; <secret> hides the text (passwords).
pub fn entry_ex(ui: &mut Ui, id_salt: impl std::hash::Hash + std::fmt::Debug, text_buf: &mut String, width: f32, secret: bool) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 25.0), Sense::hover());
    let id = ui.make_persistent_id(id_salt);
    let focused = ui.ctx().memory(|m| m.has_focus(id));
    entry_frame(ui.painter(), rect, focused, true);
    let inner = rect.shrink2(vec2(5.0, 3.0));
    let te = egui::TextEdit::singleline(text_buf)
        .id(id)
        .frame(egui::Frame::NONE)
        .font(font())
        .text_color(text_col())
        .margin(egui::Margin::ZERO)
        .align(Align2::LEFT_CENTER)
        .password(secret)
        .desired_width(inner.width());
    ui.put(inner, te)
}

/// GTK spin button. Returns true if the value changed.
pub fn spin(ui: &mut Ui, id_salt: &str, value: &mut f64, min: f64, max: f64, step: f64, digits: usize, width: f32) -> bool {
    let id = ui.make_persistent_id(("spin", id_salt));
    let (rect, _) = ui.allocate_exact_size(vec2(width, 25.0), Sense::hover());
    let btn_w = 15.0;
    let er = Rect::from_min_max(rect.min, pos2(rect.right() - btn_w, rect.bottom()));
    let focused = ui.ctx().memory(|m| m.has_focus(id));
    entry_frame(ui.painter(), er, focused, true);
    let old = *value;
    // Edit buffer kept while focused.
    let mut buf: String = ui
        .ctx()
        .data(|d| d.get_temp::<String>(id.with("buf")))
        .filter(|_| focused)
        .unwrap_or_else(|| format!("{:.*}", digits, *value));
    let te = egui::TextEdit::singleline(&mut buf)
        .id(id)
        .frame(egui::Frame::NONE)
        .font(font())
        .text_color(text_col())
        .margin(egui::Margin::ZERO)
        .align(Align2::LEFT_CENTER)
        .desired_width(er.width() - 8.0);
    let r = ui.put(er.shrink2(vec2(4.0, 3.0)), te);
    if r.has_focus() {
        ui.ctx().data_mut(|d| d.insert_temp(id.with("buf"), buf.clone()));
    }
    if r.lost_focus() || (r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
        if let Ok(v) = buf.trim().replace(',', ".").parse::<f64>() {
            *value = v.clamp(min, max);
        }
        ui.ctx().data_mut(|d| d.remove::<String>(id.with("buf")));
    }
    if r.hovered() {
        let dy = crate::app::wheel_steps(ui.ctx()).y;
        if dy != 0.0 {
            *value = (*value + step * dy.signum() as f64).clamp(min, max);
        }
    }
    let up = Rect::from_min_max(pos2(rect.right() - btn_w, rect.top()), pos2(rect.right(), rect.center().y));
    let dn = Rect::from_min_max(pos2(rect.right() - btn_w, rect.center().y), rect.max);
    for (i, br) in [up, dn].iter().enumerate() {
        let resp = ui.interact(*br, id.with(("btn", i)), Sense::click());
        let st = BtnState { hover: resp.hovered(), pressed: resp.is_pointer_button_down_on(), sensitive: true, ..Default::default() };
        button_bg(ui.painter(), *br, st, 0.0);
        arrow(ui.painter(), br.center(), 6.0, if i == 0 { Dir::Up } else { Dir::Down }, arrow_col(true));
        if resp.clicked() {
            let v = *value + if i == 0 { step } else { -step };
            *value = (v * 10f64.powi(digits as i32)).round() / 10f64.powi(digits as i32);
            *value = value.clamp(min, max);
        }
    }
    (*value - old).abs() > 1e-9
}

/// GTK combo box (text). Returns true if the selection changed.
pub fn combo(ui: &mut Ui, id_salt: &str, selected: &mut usize, items: &[String], width: f32) -> bool {
    let l = look();
    let id = ui.make_persistent_id(("combo", id_salt));
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 27.0), Sense::click());
    let mut open = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    // The comic shadow would not fit: combos are drawn as entries there.
    if l.style == Style::Comic {
        let hot = resp.hovered() || open;
        p_fill_entry_comic(ui.painter(), rect, hot, &l);
    } else {
        let st = BtnState { hover: resp.hovered(), pressed: open, sensitive: true, ..Default::default() };
        button_bg(ui.painter(), rect, st, 3.0);
    }
    let cur = items.get(*selected).cloned().unwrap_or_default();
    ui.painter().text(pos2(rect.left() + 8.0, rect.center().y), Align2::LEFT_CENTER, cur, font(), l.fg);
    if l.style == Style::Gtk {
        vsep(ui.painter(), rect.right() - 22.0, rect.top() + 5.0, rect.bottom() - 5.0);
    }
    arrow(ui.painter(), pos2(rect.right() - 11.0, rect.center().y), 7.0, Dir::Down, arrow_col(true));
    if resp.clicked() {
        open = !open;
    }
    let mut changed = false;
    if open {
        let area = egui::Area::new(id.with("area")).order(egui::Order::Foreground).fixed_pos(rect.left_bottom());
        let ctx = ui.ctx().clone();
        let r = area.show(&ctx, |ui| {
            let h = items.len() as f32 * 22.0 + 4.0;
            let extra = if l.style == Style::Comic { l.shadow } else { 0.0 };
            let (mr, _) = ui.allocate_exact_size(vec2(width + extra, h + extra), Sense::hover());
            let mr = popup_bg(ui.painter(), mr);
            for (i, it) in items.iter().enumerate() {
                let ir = Rect::from_min_size(pos2(mr.left() + 2.0, mr.top() + 2.0 + i as f32 * 22.0), vec2(mr.width() - 4.0, 22.0));
                let ri = ui.interact(ir, id.with(("item", i)), Sense::click());
                let hot = ri.hovered();
                if hot {
                    selected_bg(ui.painter(), ir, 2.0);
                }
                ui.painter().text(pos2(ir.left() + 6.0, ir.center().y), Align2::LEFT_CENTER, it, font(), if hot { l.sel_fg } else { l.fg });
                if ri.clicked() {
                    if *selected != i {
                        *selected = i;
                        changed = true;
                    }
                    open = false;
                }
            }
        });
        if r.response.clicked_elsewhere() && !resp.clicked() {
            open = false;
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(id, open));
    changed
}

fn p_fill_entry_comic(p: &Painter, r: Rect, hot: bool, l: &Look) {
    p.rect_filled(r, CornerRadius::ZERO, if hot { mix(l.base, l.sel_bg, 0.45) } else { l.base });
    border_w(p, r, 0.0, l.line, l.ink);
}

/// GTK horizontal scale. Returns (changed_now, drag_finished) so callers can
/// emulate UPDATE_DELAYED.
pub fn hscale(ui: &mut Ui, id_salt: &str, value: &mut f64, min: f64, max: f64, width: f32, digits: Option<usize>, enabled: bool) -> (bool, bool) {
    let l = look();
    let id = ui.make_persistent_id(("hscale", id_salt));
    let val_w = if digits.is_some() { 44.0 } else { 0.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(width, 24.0), Sense::hover());
    let tr = Rect::from_min_max(rect.min, pos2(rect.right() - val_w, rect.bottom()));
    let resp = ui.interact(tr, id, if enabled { Sense::click_and_drag() } else { Sense::hover() });
    let p = ui.painter();
    let slider_w = if l.style == Style::Flat { 16.0 } else { 30.0 };
    let range = (max - min).max(1e-9);
    let old = *value;
    let usable = tr.width() - slider_w;
    if enabled && (resp.dragged() || resp.clicked()) {
        if let Some(pos) = resp.interact_pointer_pos() {
            let f = ((pos.x - tr.left() - slider_w / 2.0) / usable).clamp(0.0, 1.0) as f64;
            *value = min + f * range;
            if let Some(d) = digits {
                let m = 10f64.powi(d as i32);
                *value = (*value * m).round() / m;
            }
        }
    }
    let f = ((*value - min) / range).clamp(0.0, 1.0) as f32;
    let sr = Rect::from_min_size(pos2(tr.left() + f * usable, tr.center().y - 8.0), vec2(slider_w, 16.0));
    let hot = resp.hovered() || resp.dragged();
    match l.style {
        Style::Gtk => {
            let trough = Rect::from_center_size(tr.center(), vec2(tr.width(), 6.0));
            p.rect_filled(trough, CornerRadius::same(2), shade(l.bg, 0.86));
            border(p, trough, 2.0, shade(l.bg, 0.6));
            let st = BtnState { hover: hot, pressed: false, sensitive: enabled, ..Default::default() };
            button_bg(p, sr, st, 2.0);
            for k in -1..=1 {
                let x = sr.center().x + k as f32 * 3.0;
                vline(p, x - 0.5, sr.top() + 4.0, sr.bottom() - 4.0, shade(l.bg, 0.6));
            }
        }
        Style::Flat => {
            let trough = Rect::from_center_size(tr.center(), vec2(tr.width() - slider_w, 4.0));
            p.rect_filled(trough, CornerRadius::same(2), mix(l.bg, l.fg, 0.18));
            let done = Rect::from_min_max(trough.min, pos2(sr.center().x, trough.bottom()));
            p.rect_filled(done, CornerRadius::same(2), if enabled { l.accent } else { insensitive_fg() });
            p.circle(sr.center(), 7.5, l.base, Stroke::new(if hot { 2.0 } else { 1.0 }, if hot { l.accent } else { mix(l.ink, l.fg, 0.3) }));
        }
        Style::Comic => {
            let trough = Rect::from_center_size(tr.center(), vec2(tr.width(), 8.0));
            p.rect_filled(trough, CornerRadius::ZERO, l.base);
            let done = Rect::from_min_max(trough.min, pos2(sr.center().x, trough.bottom()));
            fill(p, done, l.sel_bg);
            border_w(p, trough, 0.0, l.line, l.ink);
            let st = BtnState { hover: hot, pressed: false, sensitive: enabled, ..Default::default() };
            button_bg(p, sr, st, 0.0);
        }
    }
    if let Some(d) = digits {
        text(p, pos2(rect.right() - val_w + 6.0, rect.center().y), Align2::LEFT_CENTER, &format!("{:.*}", d, *value), font(), l.fg, enabled);
    }
    ((*value - old).abs() > 1e-12, resp.drag_stopped() || resp.clicked())
}

/// GTK notebook: tabs on top, page drawn by <body>.
pub fn notebook(ui: &mut Ui, id_salt: &str, tabs: &[String], current: &mut usize, body: impl FnOnce(&mut Ui, usize)) {
    let l = look();
    let id = ui.make_persistent_id(("notebook", id_salt));
    let avail = ui.available_rect_before_wrap();
    let tab_h = 26.0;
    let tab_font = if l.style == Style::Comic { font_bold() } else { font() };
    let mut x = avail.left() + 2.0;
    let mut tab_rects = Vec::new();
    for t in tabs {
        let w = text_width(ui, t, tab_font.clone()) + if l.style == Style::Flat { 22.0 } else { 16.0 };
        tab_rects.push(Rect::from_min_size(pos2(x, avail.top()), vec2(w, tab_h)));
        x += w + if l.style == Style::Comic { 2.0 } else { 0.0 };
    }
    let page_rect = Rect::from_min_max(pos2(avail.left(), avail.top() + tab_h - 1.0), avail.max);
    let p = ui.painter().clone();
    let mut clicked = None;
    let mut hovered = vec![false; tabs.len()];
    for (i, r) in tab_rects.iter().enumerate() {
        let resp = ui.interact(*r, id.with(i), Sense::click());
        if resp.clicked() {
            clicked = Some(i);
        }
        hovered[i] = resp.hovered();
    }
    if let Some(i) = clicked {
        *current = i;
    }
    let inner = match l.style {
        Style::Gtk => {
            p.rect_filled(page_rect, CornerRadius::ZERO, l.bg);
            border(&p, page_rect, 0.0, shade(l.bg, 0.62));
            hline(&p, page_rect.left() + 1.0, page_rect.right() - 1.0, page_rect.top() + 1.0, hi());
            for (i, r) in tab_rects.iter().enumerate() {
                if i == *current {
                    continue;
                }
                let rr = Rect::from_min_max(pos2(r.left(), r.top() + 3.0), pos2(r.right(), r.bottom()));
                let top = if hovered[i] { gshade(l.bg, 0.96) } else { gshade(l.bg, 0.92) };
                grad_rect(&p, rr, 0.0, top, gshade(l.bg, 0.86));
                p.rect_stroke(rr.shrink(0.5), CornerRadius { nw: 2, ne: 2, sw: 0, se: 0 }, Stroke::new(1.0, shade(l.bg, 0.62)), StrokeKind::Middle);
                p.text(rr.center() + vec2(0.0, 1.0), Align2::CENTER_CENTER, &tabs[i], font(), l.fg);
            }
            if let Some(r) = tab_rects.get(*current) {
                let rr = *r;
                p.rect_filled(rr, CornerRadius { nw: 2, ne: 2, sw: 0, se: 0 }, l.bg);
                p.rect_stroke(rr.shrink(0.5), CornerRadius { nw: 2, ne: 2, sw: 0, se: 0 }, Stroke::new(1.0, shade(l.bg, 0.62)), StrokeKind::Middle);
                hline(&p, rr.left() + 1.0, rr.right() - 1.0, rr.top() + 1.0, hi());
                // Merge with the page (erase the frame line under the active tab).
                fill(&p, Rect::from_min_max(pos2(rr.left() + 1.0, page_rect.top()), pos2(rr.right() - 1.0, page_rect.top() + 2.0)), l.bg);
                p.text(rr.center(), Align2::CENTER_CENTER, &tabs[*current], font(), l.fg);
            }
            page_rect.shrink(1.0)
        }
        Style::Flat => {
            p.rect_filled(page_rect, cr(l.radius), l.bg);
            border(&p, page_rect, l.radius, l.ink);
            for (i, r) in tab_rects.iter().enumerate() {
                let on = i == *current;
                let c = if on { l.fg } else { mix(l.fg, l.bg, 0.4) };
                p.text(r.center() - vec2(0.0, 1.0), Align2::CENTER_CENTER, &tabs[i], if on { font_bold() } else { font() }, c);
                if on || hovered[i] {
                    let y = r.bottom() - 2.0;
                    p.line_segment([pos2(r.left() + 6.0, y), pos2(r.right() - 6.0, y)], Stroke::new(2.0, if on { l.accent } else { l.ink }));
                }
            }
            page_rect.shrink(1.0)
        }
        Style::Comic => {
            let body = ink_box(&p, page_rect, l.bg, l.shadow);
            for (i, r) in tab_rects.iter().enumerate() {
                let on = i == *current;
                let rr = if on { *r } else { Rect::from_min_max(pos2(r.left(), r.top() + 3.0), r.max) };
                p.rect_filled(rr, CornerRadius::ZERO, if on { l.sel_bg } else if hovered[i] { mix(l.base, l.sel_bg, 0.45) } else { l.base });
                border_w(&p, rr, 0.0, l.line, l.ink);
                if on {
                    // Open into the page.
                    fill(&p, Rect::from_min_max(pos2(rr.left() + l.line, body.top()), pos2(rr.right() - l.line, body.top() + l.line + 1.0)), l.bg);
                }
                p.text(rr.center(), Align2::CENTER_CENTER, &tabs[i], tab_font.clone(), l.fg);
            }
            body.shrink(l.line)
        }
    };
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(inner.intersect(ui.clip_rect()));
    body(&mut child, *current);
    ui.allocate_rect(avail, Sense::hover());
}

/// The bold-header + indented rows section used by the preferences dialog.
pub fn section(ui: &mut Ui, header: &str, body: impl FnOnce(&mut Ui)) {
    section_label(ui, header);
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            body(ui);
        });
    });
    ui.add_space(8.0);
}

/// A row with a label at the left and a widget in a fixed-width right
/// column (PreferencePage.add_row with two items).
pub fn split_row(ui: &mut Ui, right_w: f32, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) {
    // Never past the visible area, even if a longer row widened the column.
    let avail = ui.available_width().min(ui.clip_rect().right() - 13.0 - ui.cursor().left());
    let (r, _) = ui.allocate_exact_size(vec2(avail, 27.0), Sense::hover());
    let x = r.right() - right_w;
    let mk = |r: Rect| egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center));
    left(&mut ui.new_child(mk(Rect::from_min_max(r.min, pos2(x - 12.0, r.bottom())))));
    right(&mut ui.new_child(mk(Rect::from_min_max(pos2(x, r.top()), r.max))));
}

/// Info box with a #333 border and #ddb fill (library / properties).
pub fn info_box<R>(ui: &mut Ui, size: Vec2, body: impl FnOnce(&mut Ui) -> R) -> R {
    let l = look();
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    let inner = match l.style {
        Style::Gtk => {
            p.rect_filled(rect, CornerRadius::ZERO, l.info_border);
            p.rect_filled(rect.shrink(1.0), CornerRadius::ZERO, l.info_bg);
            rect.shrink(11.0)
        }
        Style::Flat => {
            p.rect_filled(rect, cr(l.radius), l.info_bg);
            border(p, rect, l.radius, l.info_border);
            rect.shrink(11.0)
        }
        Style::Comic => {
            // A caption box, as in the panels of a comic book.
            let body = Rect::from_min_max(rect.min, rect.max - vec2(l.shadow, l.shadow));
            p.rect_filled(body.translate(vec2(l.shadow, l.shadow)), CornerRadius::ZERO, l.ink);
            p.rect_filled(body, CornerRadius::ZERO, l.info_bg);
            border_w(p, body, 0.0, l.line, l.info_border);
            body.shrink(11.0)
        }
    };
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(inner);
    child.spacing_mut().item_spacing.y = 5.0;
    body(&mut child)
}

/// Dialog action area (buttons at the bottom right, optional left ones).
pub fn action_area(ui: &mut Ui, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        left(ui);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| right(ui));
    });
}

/// Paint the dialog background.
pub fn dialog_bg(ui: &Ui) {
    let r = ui.max_rect();
    ui.painter().rect_filled(r, CornerRadius::ZERO, bg());
}
