//! continuous.rs - Continuous mode (MComix #126, #106, #76, #63, #41): the
//! pages one below the other, scrolled without breaks, for webtoons and
//! long strips. Copyright (C) 2026 Sebastian Sotomontes, GPL v2+.
//!
//! The position is kept as (current page, offset inside it), so pages whose
//! size is not known yet (still being read from the archive) can change
//! height without moving what is on screen. Only the pages on screen (and
//! the next ones) are decoded and kept as textures.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use egui::{vec2, Color32, Context, CursorIcon, Id, Rect, Sense, Ui, Vec2};

use super::{snap, wheel_steps, App, PageTex, MAX_PAGE_PIXELS, MAX_PAGE_SIDE};
use crate::gtk;
use crate::imageops;
use crate::prefs::{ZOOM_MODE_MANUAL, ZOOM_MODE_SIZE};

#[derive(Default)]
pub struct Cont {
    /// Pixels of the current page above the top of the view.
    pub off: f32,
    /// Displayed pages: texture and size in physical pixels.
    texs: HashMap<usize, (PageTex, Vec2)>,
    /// Display height of the pages built so far (for the current width).
    heights: HashMap<usize, f32>,
    /// Width and height of the page shown before, for pages not read yet.
    est: Vec2,
    /// Settings the textures were made with; other settings rebuild them.
    key: String,
    /// Steps of the wheel pushed past the end (three open the next book).
    end_pushes: i32,
    /// Pages to decode next (on screen first).
    pub wanted: Vec<usize>,
}

impl App {
    pub(crate) fn set_continuous(&mut self, on: bool) {
        if on == self.is_continuous {
            return;
        }
        self.is_continuous = on;
        self.cont = Cont::default();
        self.left_tex = None;
        self.right_tex = None;
        self.left_image = None;
        self.anim = None;
        self.hval = 0.0;
        self.vval = 0.0;
        self.draw_image(false, true);
    }

    fn gap_c(&self) -> f32 {
        self.prefs.continuous_gap.min(200) as f32
    }

    /// Rotation of a page (the preference, its Exif and its size).
    pub(crate) fn page_rotation(&self, d: &imageops::Decoded) -> u32 {
        let p = &self.prefs;
        let mut r = p.rotation;
        if p.auto_rotate_from_exif {
            r = (r + d.implied_rotation) % 360;
        }
        let (mut w, mut h) = d.img.dimensions();
        if r == 90 || r == 270 {
            std::mem::swap(&mut w, &mut h);
        }
        let extra = match p.auto_rotate_depending_on_size {
            crate::prefs::AUTOROTATE_WIDE_90 if w > h => 90,
            crate::prefs::AUTOROTATE_WIDE_270 if w > h => 270,
            crate::prefs::AUTOROTATE_TALL_90 if h > w => 90,
            crate::prefs::AUTOROTATE_TALL_270 if h > w => 270,
            _ => 0,
        };
        (r + extra) % 360
    }

    /// Display size (physical pixels) of a page of <native> size (after
    /// rotation): as wide as the view, or its own width if it is narrower
    /// (unless "stretch"), at the manual zoom, or at the fixed width.
    fn cont_size(&self, native: (u32, u32), area_w: f32) -> (u32, u32) {
        let (nw, nh) = (native.0.max(1) as f64, native.1.max(1) as f64);
        let mut w = match self.zoom_mode {
            ZOOM_MODE_MANUAL => nw * self.manual_zoom / 100.0,
            ZOOM_MODE_SIZE if self.prefs.fit_to_size_width > 0 => self.prefs.fit_to_size_width as f64,
            _ if self.prefs.stretch || nw > area_w as f64 => area_w as f64,
            _ => nw,
        };
        w = w.clamp(1.0, MAX_PAGE_SIDE as f64);
        let mut h = nh * w / nw;
        let f = (MAX_PAGE_PIXELS as f64 / (w * h).max(1.0)).sqrt();
        if f < 1.0 {
            w *= f;
            h *= f;
        }
        (w.round().max(1.0) as u32, h.round().clamp(1.0, MAX_PAGE_SIDE as f64) as u32)
    }

    fn cont_key(&self, area_w: f32) -> String {
        format!(
            "{} {} {} {:?} {} {} {} {} {} {} {} {} {}",
            self.fh.generation,
            area_w,
            self.prefs.rotation,
            self.enhancer,
            self.prefs.horizontal_flip,
            self.prefs.vertical_flip,
            self.zoom_mode,
            self.manual_zoom,
            self.prefs.stretch,
            self.prefs.fit_to_size_width,
            self.prefs.checkered_bg_for_transparent_images,
            self.prefs.auto_rotate_from_exif,
            self.prefs.auto_rotate_depending_on_size,
        )
    }

    /// Height of page <i> on screen (estimated until it has been read).
    fn cont_h(&self, i: usize) -> f32 {
        self.cont.heights.get(&i).copied().unwrap_or(if self.cont.est.y > 0.0 { self.cont.est.y } else { self.last_area_px.y.max(100.0) })
    }

    /// Make the texture of page <i> if it has been decoded. Returns true
    /// if the page is ready to be drawn.
    fn cont_build(&mut self, ctx: &Context, i: usize, area_w: f32, tile: u32) -> bool {
        if self.cont.texs.contains_key(&i) {
            return true;
        }
        let cache = self.fh.cache();
        if !cache.is_ready(i) {
            return false;
        }
        let d = cache.get(i);
        let rot = self.page_rotation(&d);
        let (ux, uy) = d.img.dimensions();
        let native = if rot == 90 || rot == 270 { (uy, ux) } else { (ux, uy) };
        let (w, _) = self.cont_size(native, area_w);
        let s = imageops::fit_in_rectangle_size(ux, uy, w as i64, -1, true, rot);
        let mut img = imageops::scale_for_display(&d.img, d.has_alpha, s.0, s.1, rot, self.prefs.checkered_bg_for_transparent_images);
        if self.prefs.horizontal_flip {
            img = imageops::flip(img, true);
        }
        if self.prefs.vertical_flip {
            img = imageops::flip(img, false);
        }
        if !self.enhancer.is_identity() {
            imageops::enhance(&mut img, &self.enhancer, d.has_alpha);
        }
        let size = vec2(img.width() as f32, img.height() as f32);
        let tex = PageTex::new(ctx, &format!("cont-{i}"), &img, tile);
        self.cont.heights.insert(i, size.y);
        self.cont.est = size;
        self.cont.texs.insert(i, (tex, size));
        true
    }

    /// Move the position so that the offset is inside the current page and
    /// the view does not go past the end. Returns true if it moved.
    fn cont_normalize(&mut self, area_h: f32) -> bool {
        let n = self.fh.get_number_of_pages();
        if n == 0 {
            return false;
        }
        let before = (self.fh.current_index(), self.cont.off);
        let gap = self.gap_c();
        let mut cur = self.fh.current_index().min(n - 1);
        let mut off = self.cont.off;
        loop {
            let h = self.cont_h(cur) + gap;
            if off >= h && cur + 1 < n {
                off -= h;
                cur += 1;
            } else {
                break;
            }
        }
        while off < 0.0 {
            if cur == 0 {
                off = 0.0;
                break;
            }
            cur -= 1;
            off += self.cont_h(cur) + gap;
        }
        // Do not scroll past the bottom of the last page.
        let mut rest = -off;
        let mut i = cur;
        while i < n && rest < area_h {
            rest += self.cont_h(i) + if i + 1 < n { gap } else { 0.0 };
            i += 1;
        }
        if rest < area_h {
            off -= area_h - rest;
            while off < 0.0 {
                if cur == 0 {
                    off = 0.0;
                    break;
                }
                cur -= 1;
                off += self.cont_h(cur) + gap;
            }
        }
        self.cont.off = off;
        if cur != self.fh.current_index() {
            self.fh.set_page(cur + 1);
            self.cont_page_changed();
        }
        before.0 != self.fh.current_index() || (before.1 - self.cont.off).abs() > 0.01
    }

    /// Scroll <dy> pixels. Returns true if the view moved.
    pub(crate) fn cont_scroll(&mut self, dy: f32) -> bool {
        let before = (self.fh.current_index(), self.cont.off);
        self.cont.off += dy;
        self.cont_normalize(self.last_area_px.y);
        let moved = before.0 != self.fh.current_index() || (before.1 - self.cont.off).abs() > 0.01;
        if moved || dy == 0.0 {
            self.cont.end_pushes = 0;
        }
        moved
    }

    /// Wheel or arrows: scroll, and after three pushes past the end of the
    /// book go on with the next (or previous) one.
    pub(crate) fn cont_scroll_flipping(&mut self, dy: f32) {
        if self.cont_scroll(dy) {
            return;
        }
        self.cont.end_pushes += if dy > 0.0 { 1 } else { -1 };
        if self.cont.end_pushes >= 3 {
            self.cont.end_pushes = 0;
            self.next_page();
        } else if self.cont.end_pushes <= -3 {
            self.cont.end_pushes = 0;
            self.previous_page();
        }
    }

    fn cont_page_changed(&mut self) {
        self.thumbbar.want_select_scroll = true;
        self.resolution.clear();
        self.cont_status();
    }

    /// Statusbar, title and page information for the page at the top.
    fn cont_status(&mut self) {
        if !self.fh.file_loaded {
            return;
        }
        let cur = self.fh.get_current_page();
        self.page_info = format!("{} / {}", cur, self.fh.get_number_of_pages());
        if let Some((_, size)) = self.cont.texs.get(&(cur - 1)) {
            let d = self.fh.cache().get(cur - 1);
            let (ux, uy) = d.img.dimensions();
            let rot = self.page_rotation(&d);
            let nw = if rot == 90 || rot == 270 { uy } else { ux };
            let pct = 100.0 * size.x as f64 / nw.max(1) as f64;
            self.scale_pct = pct;
            self.resolution = format!("{}x{} ({:.1}%)", ux, uy, pct);
        }
        self.status_filename = self.fh.get_pretty_current_filename();
        self.status_path = self.fh.get_path_to_base().map(|p| p.display().to_string()).unwrap_or_default();
        self.status_size = self.fh.page_bytes(cur).map(|b| crate::app::format_size(b.len() as u64)).unwrap_or_default();
    }

    /// Position from the top of the book (for the scrollbar), and the
    /// height of the whole book, both estimated for pages not read yet.
    fn cont_pos(&self) -> (f32, f32) {
        let gap = self.gap_c();
        let n = self.fh.get_number_of_pages();
        let cur = self.fh.current_index();
        let mut pos = 0.0;
        let mut total = 0.0;
        for i in 0..n {
            let h = self.cont_h(i) + if i + 1 < n { gap } else { 0.0 };
            if i < cur {
                pos += h;
            }
            total += h;
        }
        (pos + self.cont.off, total)
    }

    fn cont_set_pos(&mut self, v: f32) {
        self.fh.set_page(1);
        self.cont.off = v.max(0.0);
        let before = self.fh.current_index();
        self.cont_normalize(self.last_area_px.y);
        if self.fh.current_index() == before {
            self.cont_page_changed();
        }
    }

    /// The main area in continuous mode.
    pub(crate) fn cont_area(&mut self, ui: &mut Ui, area: Rect, hscroll: Option<Rect>, vscroll: Option<Rect>) {
        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point();
        let area_px = (area.size() * ppp).floor();
        let tile = ctx.input(|i| i.max_texture_side).max(2048) as u32;
        let resized = (area_px - self.last_area_px).length() > 0.5;
        self.last_area_px = area_px;
        let key = self.cont_key(area_px.x);
        if key != self.cont.key {
            // Other width or settings: make the pages again, keeping the
            // same part of the current page on screen.
            let old_h = self.cont.heights.get(&self.fh.current_index()).copied();
            self.cont.texs.clear();
            self.cont.heights.clear();
            self.cont.key = key;
            if let Some(h) = old_h.filter(|h| *h > 0.0) {
                let frac = self.cont.off / h;
                if self.fh.file_loaded && self.cont_build(&ctx, self.fh.current_index(), area_px.x, tile) {
                    self.cont.off = frac * self.cont_h(self.fh.current_index());
                }
            }
        }
        if let Some((at_bottom, scroll)) = self.redraw.take() {
            if self.fh.file_loaded {
                if scroll {
                    self.cont.off = 0.0;
                    if at_bottom && self.cont_build(&ctx, self.fh.current_index(), area_px.x, tile) {
                        self.cont.off = (self.cont_h(self.fh.current_index()) - area_px.y).max(0.0);
                    }
                }
                self.anim = None;
                self.resolution.clear();
                self.refresh_bg();
                if !std::mem::take(&mut self.msg_sticky) {
                    self.status_message = None;
                }
                self.cont_status();
            }
        }
        if resized {
            self.cont_normalize(area_px.y);
        }
        let [r, g, b] = self.bg_colour;
        let p = ui.painter_at(area);
        gtk::viewer_bg(&p, area, Color32::from_rgb(r, g, b));
        let base = snap(area.min, ppp);
        let mut widest: f32 = 0.0;
        let mut wanted = Vec::new();
        let mut waiting = false;
        if self.fh.file_loaded {
            let n = self.fh.get_number_of_pages();
            let gap = self.gap_c();
            let mut i = self.fh.current_index();
            let mut y = -self.cont.off;
            while i < n && y < area_px.y {
                wanted.push(i);
                let ready = self.cont_build(&ctx, i, area_px.x, tile);
                let h = self.cont_h(i);
                if ready {
                    let (tex, size) = &self.cont.texs[&i];
                    widest = widest.max(size.x);
                    let x = ((area_px.x - size.x) / 2.0).floor().max(0.0) - self.hval;
                    tex.paint(&p, base + vec2(x, y.round()) / ppp, ppp);
                } else {
                    // Not read yet: a quiet placeholder of the expected size.
                    waiting = true;
                    let w = if self.cont.est.x > 0.0 { self.cont.est.x.min(area_px.x) } else { area_px.x * 0.6 };
                    let x = ((area_px.x - w) / 2.0).floor();
                    let pr = Rect::from_min_size(base + vec2(x, y) / ppp, vec2(w, h) / ppp);
                    p.rect_filled(pr, 0.0, gtk::shade(Color32::from_rgb(r, g, b), 1.08));
                }
                y += h + gap;
                i += 1;
            }
            // Read ahead the next two pages and keep the one above.
            for k in [i, i + 1] {
                if k < n {
                    wanted.push(k);
                }
            }
            if let Some(&f) = wanted.first() {
                if f > 0 {
                    wanted.push(f - 1);
                }
            }
            self.fh.keep_decoded(&wanted);
            // Textures of pages far from the view are dropped.
            let keep: std::collections::HashSet<usize> = wanted.iter().copied().collect();
            self.cont.texs.retain(|k, _| keep.contains(k));
        }
        self.cont.wanted = wanted;
        // The size of the page is known once it has been drawn.
        if self.resolution.is_empty() && self.fh.file_loaded && self.cont.texs.contains_key(&self.fh.current_index()) {
            self.cont_status();
        }
        if waiting {
            ctx.request_repaint_after(Duration::from_millis(30));
            // A page that arrives can change the heights: stay in range.
            self.cont_normalize(area_px.y);
        }
        let h_upper = (widest - area_px.x).max(0.0);
        self.hval = self.hval.clamp(0.0, h_upper);

        // Scrollbars
        if let Some(sr) = vscroll {
            let (pos, total) = self.cont_pos();
            let mut v = pos;
            if gtk::scrollbar(ui, Id::unique("main-vscroll"), sr, true, &mut v, total.max(area_px.y), area_px.y, 15.0 * ppp) {
                self.cont_set_pos(v);
            }
        }
        if let Some(sr) = hscroll {
            let mut v = self.hval;
            if gtk::scrollbar(ui, Id::unique("main-hscroll"), sr, false, &mut v, widest.max(area_px.x), area_px.x, 15.0 * ppp) {
                self.hval = v.clamp(0.0, h_upper);
            }
        }

        // Mouse
        let resp = ui.interact(area, Id::unique("main-area"), Sense::click_and_drag());
        if self.open_menu.is_none() {
            if resp.dragged_by(egui::PointerButton::Primary) {
                let d = resp.drag_delta() * ppp;
                if d != Vec2::ZERO {
                    self.drag_moved = true;
                    self.cont_scroll(-d.y);
                    self.hval = (self.hval - d.x).clamp(0.0, h_upper);
                }
                ctx.set_cursor_icon(CursorIcon::Move);
            }
            if resp.double_clicked_by(egui::PointerButton::Primary) && self.prefs.double_click_fullscreen {
                self.pending_click = None;
                let on = !self.is_fullscreen;
                self.set_fullscreen(&ctx, on);
            } else if resp.clicked_by(egui::PointerButton::Primary) {
                if self.prefs.double_click_fullscreen {
                    self.pending_click = Some(ctx.input(|i| i.time));
                } else {
                    self.next_page();
                }
            }
            if resp.secondary_clicked() {
                let pos = resp.interact_pointer_pos().unwrap_or(area.center());
                self.open_menu = Some(super::OpenMenu::Context(pos));
                self.popup_state = Default::default();
            }
            let (back, fwd) = ctx.input(|i| (i.pointer.button_pressed(egui::PointerButton::Extra1), i.pointer.button_pressed(egui::PointerButton::Extra2)));
            if back && resp.hovered() {
                self.previous_page();
            }
            if fwd && resp.hovered() {
                self.next_page();
            }
            if resp.hovered() {
                let steps = wheel_steps(&ctx);
                let ctrl = ctx.input(|i| i.modifiers.command);
                if ctrl {
                    if steps.y != 0.0 && self.fh.file_loaded {
                        self.zoom_by(1.15f64.powf(steps.y as f64));
                    }
                } else {
                    // A wheel step scrolls a fifth of the view (at least
                    // 70 px, like the other modes).
                    let step = (area_px.y / 5.0).max(70.0);
                    let mut n = steps.y;
                    while n.abs() >= 1.0 {
                        self.cont_scroll_flipping(if n > 0.0 { -step } else { step });
                        n -= n.signum();
                    }
                    if steps.x != 0.0 {
                        self.hval = (self.hval - steps.x * 70.0).clamp(0.0, h_upper);
                    }
                }
            }
            self.touch_gestures(&ctx, area);
        }
        if self.osd_until.is_some_and(|t| t > Instant::now()) && self.fh.file_loaded {
            self.draw_osd(&ctx, area);
            ctx.request_repaint_after(Duration::from_millis(250));
        } else if self.osd_until.is_some() {
            self.osd_until = None;
        }
        if self.is_fullscreen && resp.hovered() && self.last_pointer_move.elapsed() > Duration::from_secs(2) && !resp.dragged() {
            ctx.set_cursor_icon(CursorIcon::None);
        }
        self.dialogs.main_area_rect = Some(area);
    }

    /// Displayed height (pixels) of page <i> if it has been built; for tests.
    pub(crate) fn cont_built_height(&self, i: usize) -> Option<f32> {
        self.cont.heights.get(&i).copied()
    }
}
