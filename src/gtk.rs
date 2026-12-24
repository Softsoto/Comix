//! gtk.rs - A small GTK+ 2 / Clearlooks look-alike widget kit painted with
//! egui, so Comix keeps the exact look of 2009 on any OS (with HiDPI).

use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontFamily, FontId, Mesh, Painter, Pos2, Rect, Response, Sense,
    Shape, Stroke, StrokeKind, TextureHandle, Ui, Vec2,
};

// --------------------------------------------------------------------------
// Clearlooks palette
// --------------------------------------------------------------------------
pub const BG: Color32 = Color32::from_rgb(0xED, 0xEC, 0xEB);
pub const FG: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
pub const BASE: Color32 = Color32::WHITE;
pub const TEXT: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1A);
pub const SEL_BG: Color32 = Color32::from_rgb(0x86, 0xAB, 0xD9);
pub const SEL_FG: Color32 = Color32::WHITE;
pub const TOOLTIP_BG: Color32 = Color32::from_rgb(0xF5, 0xF5, 0xB5);
pub const INFO_BG: Color32 = Color32::from_rgb(0xDD, 0xDD, 0xBB);
pub const INFO_BORDER: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);

pub const FONT_SIZE: f32 = 13.0;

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
    FontId::new(FONT_SIZE, FontFamily::Proportional)
}
pub fn font_bold() -> FontId {
    FontId::new(FONT_SIZE, FontFamily::Name("Bold".into()))
}
pub fn font_italic() -> FontId {
    FontId::new(FONT_SIZE, FontFamily::Name("Italic".into()))
}
pub fn font_small() -> FontId {
    FontId::new(FONT_SIZE * 0.84, FontFamily::Proportional)
}
pub fn font_mono() -> FontId {
    FontId::new(FONT_SIZE * 0.9, FontFamily::Monospace)
}
pub fn font_sized(size: f32, bold: bool) -> FontId {
    FontId::new(size, if bold { FontFamily::Name("Bold".into()) } else { FontFamily::Proportional })
}

pub fn insensitive_fg() -> Color32 {
    shade(BG, 0.62)
}

// --------------------------------------------------------------------------
// Primitive painting
// --------------------------------------------------------------------------

fn lerp_col(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()), m(a.a(), b.a()))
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
    p.rect_stroke(r.shrink(0.5), CornerRadius::same(radius as u8), Stroke::new(1.0, c), StrokeKind::Middle);
}

pub fn hline(p: &Painter, x0: f32, x1: f32, y: f32, c: Color32) {
    p.line_segment([pos2(x0, y + 0.5), pos2(x1, y + 0.5)], Stroke::new(1.0, c));
}

pub fn vline(p: &Painter, x: f32, y0: f32, y1: f32, c: Color32) {
    p.line_segment([pos2(x + 0.5, y0), pos2(x + 0.5, y1)], Stroke::new(1.0, c));
}

/// Etched horizontal separator (dark line + light line).
pub fn hsep(p: &Painter, x0: f32, x1: f32, y: f32) {
    hline(p, x0, x1, y, shade(BG, 0.78));
    hline(p, x0, x1, y + 1.0, Color32::WHITE);
}

pub fn vsep(p: &Painter, x: f32, y0: f32, y1: f32) {
    vline(p, x, y0, y1, shade(BG, 0.78));
    vline(p, x + 1.0, y0, y1, Color32::WHITE);
}

/// GTK "shadow in" frame (scrolled windows, entries).
pub fn shadow_in(p: &Painter, r: Rect) {
    border(p, r, 0.0, shade(BG, 0.62));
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

/// Text drawn like GTK insensitive labels (embossed) when !sensitive.
pub fn text(p: &Painter, pos: Pos2, align: Align2, s: &str, f: FontId, c: Color32, sensitive: bool) -> Rect {
    if sensitive {
        p.text(pos, align, s, f, c)
    } else {
        p.text(pos + vec2(1.0, 1.0), align, s, f.clone(), Color32::WHITE);
        p.text(pos, align, s, f, insensitive_fg())
    }
}

pub fn text_width(ui: &Ui, s: &str, f: FontId) -> f32 {
    ui.painter().layout_no_wrap(s.to_string(), f, FG).size().x
}

pub fn text_width_ctx(ctx: &egui::Context, s: &str, f: FontId) -> f32 {
    ctx.fonts_mut(|fo| fo.layout_no_wrap(s.to_string(), f, FG).size().x)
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

/// Clearlooks button background.
pub fn button_bg(p: &Painter, r: Rect, st: BtnState, radius: f32) {
    let base = BG;
    let r_in = r.shrink(1.0);
    if !st.sensitive {
        grad_rect(p, r_in, radius, shade(base, 1.02), shade(base, 0.98));
        border(p, r, radius, shade(base, 0.8));
        return;
    }
    if st.pressed || st.active {
        grad_rect(p, r_in, radius, shade(base, 0.82), shade(base, 0.92));
        border(p, r, radius, shade(base, 0.55));
        hline(p, r.left() + 2.0, r.right() - 2.0, r.top() + 1.0, shade(base, 0.74));
    } else {
        let (t, b) = if st.hover { (shade(base, 1.1), shade(base, 1.0)) } else { (shade(base, 1.06), shade(base, 0.93)) };
        grad_rect(p, r_in, radius, t, b);
        border(p, r, radius, shade(base, 0.58));
        hline(p, r.left() + 2.0, r.right() - 2.0, r.top() + 1.0, Color32::from_white_alpha(170));
    }
    if st.focus {
        p.rect_stroke(r.shrink(3.0), CornerRadius::same(1), Stroke::new(1.0, shade(SEL_BG, 0.85)), StrokeKind::Middle);
    }
}

/// Selected-row / prelight menu item background (Clearlooks "selected").
pub fn selected_bg(p: &Painter, r: Rect, radius: f32) {
    grad_rect(p, r, radius, shade(SEL_BG, 1.08), shade(SEL_BG, 0.92));
    border(p, r, radius, shade(SEL_BG, 0.82));
}

pub fn check_box(p: &Painter, r: Rect, checked: bool, sensitive: bool, hover: bool) {
    let fillc = if !sensitive { BG } else if hover { shade(BASE, 0.98) } else { BASE };
    p.rect_filled(r, CornerRadius::same(1), fillc);
    border(p, r, 1.0, if sensitive { shade(BG, 0.55) } else { shade(BG, 0.75) });
    hline(p, r.left() + 1.0, r.right() - 1.0, r.top() + 1.0, shade(BG, 0.9));
    if checked {
        let c = if sensitive { TEXT } else { insensitive_fg() };
        let x = r.left();
        let y = r.top();
        let w = r.width();
        let pts = [
            pos2(x + w * 0.22, y + w * 0.5),
            pos2(x + w * 0.42, y + w * 0.72),
            pos2(x + w * 0.80, y + w * 0.26),
        ];
        p.line(pts.to_vec(), Stroke::new(2.0, c));
    }
}

pub fn radio_dot(p: &Painter, r: Rect, on: bool, sensitive: bool, hover: bool) {
    let c = r.center();
    let rad = r.width() / 2.0;
    let fillc = if !sensitive { BG } else if hover { shade(BASE, 0.98) } else { BASE };
    p.circle(c, rad - 0.5, fillc, Stroke::new(1.0, if sensitive { shade(BG, 0.55) } else { shade(BG, 0.75) }));
    if on {
        p.circle_filled(c, rad * 0.4, if sensitive { TEXT } else { insensitive_fg() });
    }
}

pub fn progress_bar(p: &Painter, r: Rect, frac: f32) {
    p.rect_filled(r, CornerRadius::same(2), shade(BG, 0.92));
    border(p, r, 2.0, shade(BG, 0.62));
    let w = (r.width() - 2.0) * frac.clamp(0.0, 1.0);
    if w > 1.0 {
        let fr = Rect::from_min_size(r.min + vec2(1.0, 1.0), vec2(w, r.height() - 2.0));
        selected_bg(p, fr, 1.0);
    }
}

/// Resize grip in the bottom-right corner of a statusbar.
pub fn resize_grip(p: &Painter, r: Rect) {
    for i in 0..3 {
        let o = 4.0 * i as f32 + 3.0;
        let a = pos2(r.right() - o, r.bottom() - 2.0);
        let b = pos2(r.right() - 2.0, r.bottom() - o);
        p.line_segment([a, b], Stroke::new(1.0, shade(BG, 0.6)));
        p.line_segment([a + vec2(1.0, 0.0), b + vec2(0.0, 1.0)], Stroke::new(1.0, Color32::WHITE));
    }
}

// --------------------------------------------------------------------------
// Scrollbar (Clearlooks: blue slider, stepper buttons with arrows)
// --------------------------------------------------------------------------
pub const SCROLLBAR_W: f32 = 15.0;

/// A Clearlooks scrollbar in <rect>. <value> is in [0, upper - page].
/// Returns true if the value changed.
pub fn scrollbar(ui: &mut Ui, id: egui::Id, rect: Rect, vertical: bool, value: &mut f32, upper: f32, page: f32, step: f32) -> bool {
    let p = ui.painter_at(rect);
    let old = *value;
    let max_v = (upper - page).max(0.0);
    let len = if vertical { rect.height() } else { rect.width() };
    let thick = if vertical { rect.width() } else { rect.height() };
    let stepper = thick.min(len / 3.0);
    // Trough
    fill(&p, rect, shade(BG, 0.92));
    border(&p, rect, 0.0, shade(BG, 0.7));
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
        arrow(&p, sr.center(), 7.0, d, if sens { Color32::BLACK } else { insensitive_fg() });
        if sens && (resp.clicked() || (resp.is_pointer_button_down_on() && ui.input(|i| i.pointer.press_start_time().map(|t| i.time - t > 0.4).unwrap_or(false)))) {
            *value += if i == 0 { -step } else { step };
            ui.ctx().request_repaint();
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
        let sc = if hot { shade(SEL_BG, 1.06) } else { SEL_BG };
        if vertical {
            let mut m = Mesh::default();
            // Horizontal gradient for a vertical slider.
            let r = slider.shrink(1.0);
            let (a, b) = (shade(sc, 1.1), shade(sc, 0.92));
            let i0 = m.vertices.len() as u32;
            m.colored_vertex(r.left_top(), a);
            m.colored_vertex(r.right_top(), b);
            m.colored_vertex(r.right_bottom(), b);
            m.colored_vertex(r.left_bottom(), a);
            m.add_triangle(i0, i0 + 1, i0 + 2);
            m.add_triangle(i0, i0 + 2, i0 + 3);
            p.add(Shape::mesh(m));
        } else {
            grad_rect(&p, slider.shrink(1.0), 0.0, shade(sc, 1.1), shade(sc, 0.92));
        }
        border(&p, slider, 1.0, shade(SEL_BG, 0.7));
        // Grip lines
        let c = slider.center();
        for k in -1..=1 {
            let o = k as f32 * 3.0;
            if vertical {
                hline(&p, c.x - 3.0, c.x + 3.0, c.y + o - 0.5, shade(SEL_BG, 0.7));
            } else {
                vline(&p, c.x + o - 0.5, c.y - 3.0, c.y + 3.0, shade(SEL_BG, 0.7));
            }
        }
    }
    *value = value.clamp(0.0, max_v);
    (*value - old).abs() > f32::EPSILON
}

// --------------------------------------------------------------------------
// Widgets
// --------------------------------------------------------------------------

pub fn label(ui: &mut Ui, s: &str) -> Response {
    styled_label(ui, s, font(), FG, true)
}

pub fn label_sens(ui: &mut Ui, s: &str, sensitive: bool) -> Response {
    styled_label(ui, s, font(), FG, sensitive)
}

pub fn bold_label(ui: &mut Ui, s: &str) -> Response {
    styled_label(ui, s, font_bold(), FG, true)
}

pub fn italic_label(ui: &mut Ui, s: &str) -> Response {
    styled_label(ui, s, font_italic(), FG, true)
}

pub fn styled_label(ui: &mut Ui, s: &str, f: FontId, c: Color32, sensitive: bool) -> Response {
    let galley = ui.painter().layout_no_wrap(s.to_string(), f.clone(), c);
    let (rect, resp) = ui.allocate_exact_size(galley.size(), Sense::hover());
    text(ui.painter(), rect.left_top(), Align2::LEFT_TOP, s, f, c, sensitive);
    resp
}

/// Wrapped label limited to <width>.
pub fn wrapped_label(ui: &mut Ui, s: &str, f: FontId, width: f32) -> Response {
    let galley = ui.painter().layout(s.to_string(), f, FG, width);
    let (rect, resp) = ui.allocate_exact_size(galley.size(), Sense::hover());
    ui.painter().galley(rect.left_top(), galley, FG);
    resp
}

/// GTK push button with optional icon. Min size 85x27 for dialog buttons
/// when <dialog> is true.
pub fn button(ui: &mut Ui, icon: Option<&TextureHandle>, label: &str, enabled: bool) -> Response {
    button_ex(ui, icon, label, enabled, true)
}

pub fn button_ex(ui: &mut Ui, icon: Option<&TextureHandle>, label: &str, enabled: bool, dialog: bool) -> Response {
    let tw = if label.is_empty() { 0.0 } else { text_width(ui, label, font()) };
    let iw = if icon.is_some() { 16.0 + if label.is_empty() { 0.0 } else { 4.0 } } else { 0.0 };
    let w = (tw + iw + 20.0).max(if dialog { 85.0 } else { 0.0 });
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 27.0), if enabled { Sense::click() } else { Sense::hover() });
    let st = BtnState {
        hover: enabled && resp.hovered(),
        pressed: enabled && resp.is_pointer_button_down_on(),
        sensitive: enabled,
        focus: resp.has_focus(),
        ..Default::default()
    };
    let p = ui.painter();
    button_bg(p, rect, st, 3.0);
    let off = if st.pressed { vec2(1.0, 1.0) } else { Vec2::ZERO };
    let content_w = tw + iw;
    let mut x = rect.center().x - content_w / 2.0 + off.x;
    if let Some(ic) = icon {
        let r = Rect::from_min_size(pos2(x, rect.center().y - 8.0 + off.y), vec2(16.0, 16.0));
        let tint = if enabled { Color32::WHITE } else { Color32::from_white_alpha(110) };
        p.image(ic.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
        x += iw;
    }
    if !label.is_empty() {
        text(p, pos2(x, rect.center().y + off.y), Align2::LEFT_CENTER, label, font(), FG, enabled);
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
    text(p, pos2(br.right() + 6.0, rect.center().y), Align2::LEFT_CENTER, label, font(), FG, enabled);
    resp
}

pub fn radio(ui: &mut Ui, on: bool, label: &str, enabled: bool) -> Response {
    let tw = text_width(ui, label, font());
    let (rect, resp) = ui.allocate_exact_size(vec2(13.0 + 6.0 + tw + 2.0, 18.0), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let br = Rect::from_min_size(pos2(rect.left(), rect.center().y - 6.5), vec2(13.0, 13.0));
    radio_dot(p, br, on, enabled, resp.hovered());
    text(p, pos2(br.right() + 6.0, rect.center().y), Align2::LEFT_CENTER, label, font(), FG, enabled);
    resp
}

fn entry_frame(p: &Painter, r: Rect, focused: bool, enabled: bool) {
    p.rect_filled(r, CornerRadius::ZERO, if enabled { BASE } else { BG });
    border(p, r, 0.0, if focused { shade(SEL_BG, 0.8) } else { shade(BG, 0.58) });
    hline(p, r.left() + 1.0, r.right() - 1.0, r.top() + 1.0, shade(BG, 0.88));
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
    let inner = rect.shrink2(vec2(4.0, 3.0));
    let te = egui::TextEdit::singleline(text_buf)
        .id(id)
        .frame(egui::Frame::NONE)
        .font(font())
        .text_color(TEXT)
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
        .text_color(TEXT)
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
        arrow(ui.painter(), br.center(), 6.0, if i == 0 { Dir::Up } else { Dir::Down }, Color32::BLACK);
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
    let id = ui.make_persistent_id(("combo", id_salt));
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 27.0), Sense::click());
    let mut open = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let st = BtnState { hover: resp.hovered(), pressed: open, sensitive: true, ..Default::default() };
    button_bg(ui.painter(), rect, st, 3.0);
    let cur = items.get(*selected).cloned().unwrap_or_default();
    ui.painter().text(pos2(rect.left() + 8.0, rect.center().y), Align2::LEFT_CENTER, cur, font(), FG);
    vsep(ui.painter(), rect.right() - 22.0, rect.top() + 5.0, rect.bottom() - 5.0);
    arrow(ui.painter(), pos2(rect.right() - 11.0, rect.center().y), 7.0, Dir::Down, Color32::BLACK);
    if resp.clicked() {
        open = !open;
    }
    let mut changed = false;
    if open {
        let area = egui::Area::new(id.with("area")).order(egui::Order::Foreground).fixed_pos(rect.left_bottom());
        let ctx = ui.ctx().clone();
        let r = area.show(&ctx, |ui| {
            let h = items.len() as f32 * 22.0 + 4.0;
            let (mr, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
            ui.painter().rect_filled(mr, CornerRadius::ZERO, shade(BG, 1.04));
            border(ui.painter(), mr, 0.0, shade(BG, 0.55));
            for (i, it) in items.iter().enumerate() {
                let ir = Rect::from_min_size(pos2(mr.left() + 2.0, mr.top() + 2.0 + i as f32 * 22.0), vec2(width - 4.0, 22.0));
                let ri = ui.interact(ir, id.with(("item", i)), Sense::click());
                let hot = ri.hovered();
                if hot {
                    selected_bg(ui.painter(), ir, 2.0);
                }
                ui.painter().text(pos2(ir.left() + 6.0, ir.center().y), Align2::LEFT_CENTER, it, font(), if hot { SEL_FG } else { FG });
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

/// GTK horizontal scale. Returns (changed_now, drag_finished) so callers can
/// emulate UPDATE_DELAYED.
pub fn hscale(ui: &mut Ui, id_salt: &str, value: &mut f64, min: f64, max: f64, width: f32, digits: Option<usize>, enabled: bool) -> (bool, bool) {
    let id = ui.make_persistent_id(("hscale", id_salt));
    let val_w = if digits.is_some() { 44.0 } else { 0.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(width, 24.0), Sense::hover());
    let tr = Rect::from_min_max(rect.min, pos2(rect.right() - val_w, rect.bottom()));
    let resp = ui.interact(tr, id, if enabled { Sense::click_and_drag() } else { Sense::hover() });
    let p = ui.painter();
    let slider_w = 30.0;
    let trough = Rect::from_center_size(tr.center(), vec2(tr.width(), 6.0));
    p.rect_filled(trough, CornerRadius::same(2), shade(BG, 0.86));
    border(p, trough, 2.0, shade(BG, 0.6));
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
    let st = BtnState { hover: resp.hovered() || resp.dragged(), pressed: false, sensitive: enabled, ..Default::default() };
    button_bg(p, sr, st, 2.0);
    for k in -1..=1 {
        let x = sr.center().x + k as f32 * 3.0;
        vline(p, x - 0.5, sr.top() + 4.0, sr.bottom() - 4.0, shade(BG, 0.6));
    }
    if let Some(d) = digits {
        text(p, pos2(rect.right() - val_w + 6.0, rect.center().y), Align2::LEFT_CENTER, &format!("{:.*}", d, *value), font(), FG, enabled);
    }
    ((*value - old).abs() > 1e-12, resp.drag_stopped() || resp.clicked())
}

/// GTK notebook: tabs on top, page drawn by <body>.
pub fn notebook(ui: &mut Ui, id_salt: &str, tabs: &[String], current: &mut usize, body: impl FnOnce(&mut Ui, usize)) {
    let id = ui.make_persistent_id(("notebook", id_salt));
    let avail = ui.available_rect_before_wrap();
    let tab_h = 26.0;
    let mut x = avail.left() + 2.0;
    let mut tab_rects = Vec::new();
    for t in tabs {
        let w = text_width(ui, t, font()) + 16.0;
        tab_rects.push(Rect::from_min_size(pos2(x, avail.top()), vec2(w, tab_h)));
        x += w;
    }
    let page_rect = Rect::from_min_max(pos2(avail.left(), avail.top() + tab_h - 1.0), avail.max);
    let p = ui.painter().clone();
    // Page frame
    p.rect_filled(page_rect, CornerRadius::ZERO, BG);
    border(&p, page_rect, 0.0, shade(BG, 0.62));
    hline(&p, page_rect.left() + 1.0, page_rect.right() - 1.0, page_rect.top() + 1.0, Color32::WHITE);
    for (i, r) in tab_rects.iter().enumerate() {
        let resp = ui.interact(*r, id.with(i), Sense::click());
        if resp.clicked() {
            *current = i;
        }
        if i == *current {
            continue;
        }
        let rr = Rect::from_min_max(pos2(r.left(), r.top() + 3.0), pos2(r.right(), r.bottom()));
        let top = if resp.hovered() { shade(BG, 0.96) } else { shade(BG, 0.92) };
        grad_rect(&p, rr, 0.0, top, shade(BG, 0.86));
        p.rect_stroke(rr.shrink(0.5), CornerRadius { nw: 2, ne: 2, sw: 0, se: 0 }, Stroke::new(1.0, shade(BG, 0.62)), StrokeKind::Middle);
        p.text(rr.center() + vec2(0.0, 1.0), Align2::CENTER_CENTER, &tabs[i], font(), FG);
    }
    if let Some(r) = tab_rects.get(*current) {
        let rr = *r;
        p.rect_filled(rr, CornerRadius { nw: 2, ne: 2, sw: 0, se: 0 }, BG);
        p.rect_stroke(rr.shrink(0.5), CornerRadius { nw: 2, ne: 2, sw: 0, se: 0 }, Stroke::new(1.0, shade(BG, 0.62)), StrokeKind::Middle);
        hline(&p, rr.left() + 1.0, rr.right() - 1.0, rr.top() + 1.0, Color32::WHITE);
        // Merge with the page (erase the frame line under the active tab).
        fill(&p, Rect::from_min_max(pos2(rr.left() + 1.0, page_rect.top()), pos2(rr.right() - 1.0, page_rect.top() + 2.0)), BG);
        p.text(rr.center(), Align2::CENTER_CENTER, &tabs[*current], font(), FG);
    }
    let inner = page_rect.shrink(1.0);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(inner.intersect(ui.clip_rect()));
    body(&mut child, *current);
    ui.allocate_rect(avail, Sense::hover());
}

/// The bold-header + indented rows section used by the preferences dialog.
pub fn section(ui: &mut Ui, header: &str, body: impl FnOnce(&mut Ui)) {
    bold_label(ui, header);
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
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, INFO_BORDER);
    ui.painter().rect_filled(rect.shrink(1.0), CornerRadius::ZERO, INFO_BG);
    let inner = rect.shrink(11.0);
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
    ui.painter().rect_filled(r, CornerRadius::ZERO, BG);
}
