//! menu.rs - GTK2-style menus (menubar dropdowns, popups and submenus).

use egui::{pos2, vec2, Align2, Color32, Context, CornerRadius, Id, Pos2, Rect, Sense};

use crate::gtk::{self, shade, BG, FG, SEL_FG};
use crate::icons::Icons;

/// Every action Comix can perform from menus, toolbar or keyboard.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Act {
    NextPage,
    PreviousPage,
    FirstPage,
    LastPage,
    ZoomIn,
    ZoomOut,
    ZoomOriginal,
    Close,
    Quit,
    Rotate90,
    Rotate180,
    Rotate270,
    FlipHoriz,
    FlipVert,
    Fullscreen,
    DoublePage,
    Toolbar,
    Menubar,
    Statusbar,
    Scrollbar,
    Thumbnails,
    HideAll,
    MangaMode,
    KeepTransformation,
    Slideshow,
    Lens,
    BestFit,
    FitWidth,
    FitHeight,
    FitManual,
    About,
    Comments,
    EditArchive,
    Open,
    Properties,
    EnhanceImage,
    ThumbnailMaintenance,
    Preferences,
    Library,
    AddBookmark,
    EditBookmarks,
    ClearBookmarks,
    OpenBookmark(usize),
    OpenRecent(usize),
    ClearRecent,
    /// Actions owned by other windows (library, editors).
    Custom(u32),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Normal,
    Check(bool),
    Radio(bool),
}

#[derive(Clone)]
pub enum Item {
    Action { act: Act, label: String, icon: Option<&'static str>, accel: String, sensitive: bool, kind: Kind },
    Sep,
    Sub { label: String, icon: Option<&'static str>, items: Vec<Item>, sensitive: bool },
}

impl Item {
    pub fn act(act: Act, label: String, icon: Option<&'static str>, accel: &str, sensitive: bool) -> Item {
        Item::Action { act, label, icon, accel: accel.to_string(), sensitive, kind: Kind::Normal }
    }
    pub fn check(act: Act, label: String, accel: &str, on: bool, sensitive: bool) -> Item {
        Item::Action { act, label, icon: None, accel: accel.to_string(), sensitive, kind: Kind::Check(on) }
    }
    pub fn radio(act: Act, label: String, accel: &str, on: bool, sensitive: bool) -> Item {
        Item::Action { act, label, icon: None, accel: accel.to_string(), sensitive, kind: Kind::Radio(on) }
    }
}

const ITEM_H: f32 = 23.0;
const SEP_H: f32 = 7.0;

#[derive(Default, Clone)]
pub struct PopupState {
    /// Index of the open submenu at each level.
    pub sub_open: Vec<usize>,
}

pub enum MenuResult {
    None,
    Act(Act),
    Close,
}

fn item_h(it: &Item) -> f32 {
    if matches!(it, Item::Sep) { SEP_H } else { ITEM_H }
}

fn level_size(ctx: &Context, items: &[Item]) -> egui::Vec2 {
    let mut lw: f32 = 60.0;
    let mut aw: f32 = 0.0;
    let mut h = 6.0;
    for it in items {
        h += item_h(it);
        match it {
            Item::Action { label, accel, .. } => {
                lw = lw.max(gtk::text_width_ctx(ctx, label, gtk::font()));
                if !accel.is_empty() {
                    aw = aw.max(gtk::text_width_ctx(ctx, accel, gtk::font()));
                }
            }
            Item::Sub { label, .. } => lw = lw.max(gtk::text_width_ctx(ctx, label, gtk::font()) + 16.0),
            Item::Sep => {}
        }
    }
    vec2(28.0 + lw + if aw > 0.0 { 32.0 + aw } else { 0.0 } + 22.0, h)
}

/// Show a (possibly nested) menu at <pos>. <ignore> is a rect (e.g. the
/// menubar) where clicks do not close the menu.
pub fn show_popup(ctx: &Context, id: Id, pos: Pos2, items: &[Item], icons: &Icons, st: &mut PopupState, ignore: Option<Rect>) -> MenuResult {
    let mut result = MenuResult::None;
    let mut rects: Vec<Rect> = Vec::new();
    let screen = ctx.content_rect();
    let mut level_items: &[Item] = items;
    let mut level_pos = pos;
    let mut level = 0usize;
    loop {
        let size = level_size(ctx, level_items);
        // Keep the menu on screen.
        let mut p = level_pos;
        if p.x + size.x > screen.right() {
            p.x = (screen.right() - size.x).max(screen.left());
        }
        if p.y + size.y > screen.bottom() {
            p.y = (screen.bottom() - size.y).max(screen.top());
        }
        let mut next: Option<(usize, Pos2)> = None;
        let open_idx = st.sub_open.get(level).copied();
        let area = egui::Area::new(id.with(("menu", level))).order(egui::Order::Foreground).fixed_pos(p).constrain(false);
        let r = area.show(ctx, |ui| {
            let (mr, _) = ui.allocate_exact_size(size, Sense::click());
            let pa = ui.painter();
            pa.rect_filled(mr, CornerRadius::ZERO, shade(BG, 1.04));
            gtk::border(pa, mr, 0.0, shade(BG, 0.55));
            let mut y = mr.top() + 3.0;
            for (i, it) in level_items.iter().enumerate() {
                let h = item_h(it);
                let ir = Rect::from_min_size(pos2(mr.left() + 3.0, y), vec2(mr.width() - 6.0, h));
                y += h;
                match it {
                    Item::Sep => {
                        gtk::hsep(pa, ir.left() + 1.0, ir.right() - 1.0, ir.center().y - 1.0);
                    }
                    Item::Action { act, label, icon, accel, sensitive, kind } => {
                        let resp = ui.interact(ir, id.with(("it", level, i)), Sense::click());
                        let hot = *sensitive && resp.hovered();
                        if resp.hovered() {
                            st.sub_open.truncate(level);
                        }
                        if hot {
                            gtk::selected_bg(pa, ir, 2.0);
                        }
                        let fg = if hot { SEL_FG } else { FG };
                        let lr = Rect::from_min_size(pos2(ir.left() + 4.0, ir.center().y - 8.0), vec2(16.0, 16.0));
                        match kind {
                            Kind::Check(on) => gtk::check_box(pa, lr.shrink(1.5), *on, *sensitive, false),
                            Kind::Radio(on) => gtk::radio_dot(pa, lr.shrink(1.5), *on, *sensitive, false),
                            Kind::Normal => {
                                if let Some(t) = icon.and_then(|n| icons.get(n)) {
                                    let tint = if *sensitive { Color32::WHITE } else { Color32::from_white_alpha(100) };
                                    pa.image(t.id(), lr, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
                                }
                            }
                        }
                        gtk::text(pa, pos2(ir.left() + 26.0, ir.center().y), Align2::LEFT_CENTER, label, gtk::font(), fg, *sensitive);
                        if !accel.is_empty() {
                            gtk::text(pa, pos2(ir.right() - 8.0, ir.center().y), Align2::RIGHT_CENTER, accel, gtk::font(), fg, *sensitive);
                        }
                        if *sensitive && resp.clicked() {
                            result = MenuResult::Act(*act);
                        }
                    }
                    Item::Sub { label, icon, sensitive, .. } => {
                        let resp = ui.interact(ir, id.with(("it", level, i)), Sense::click());
                        let is_open = open_idx == Some(i);
                        if *sensitive && (resp.hovered() || resp.clicked()) && !is_open {
                            st.sub_open.truncate(level);
                            st.sub_open.push(i);
                        }
                        let hot = *sensitive && (resp.hovered() || open_idx == Some(i));
                        if hot {
                            gtk::selected_bg(pa, ir, 2.0);
                        }
                        let fg = if hot { SEL_FG } else { FG };
                        if let Some(t) = icon.and_then(|n| icons.get(n)) {
                            let lr = Rect::from_min_size(pos2(ir.left() + 4.0, ir.center().y - 8.0), vec2(16.0, 16.0));
                            pa.image(t.id(), lr, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                        }
                        gtk::text(pa, pos2(ir.left() + 26.0, ir.center().y), Align2::LEFT_CENTER, label, gtk::font(), fg, *sensitive);
                        gtk::arrow(pa, pos2(ir.right() - 9.0, ir.center().y), 7.0, gtk::Dir::Right, fg);
                        if open_idx == Some(i) {
                            next = Some((i, pos2(mr.right() - 3.0, ir.top() - 3.0)));
                        }
                    }
                }
            }
        });
        rects.push(r.response.rect);
        match next {
            Some((i, np)) => {
                if let Some(Item::Sub { items, .. }) = level_items.get(i) {
                    level_items = items;
                    level_pos = np;
                    level += 1;
                } else {
                    break;
                }
            }
            None => break,
        }
    }
    if matches!(result, MenuResult::None) {
        let (pressed, ppos, esc) = ctx.input(|i| (i.pointer.any_pressed(), i.pointer.interact_pos(), i.key_pressed(egui::Key::Escape)));
        if esc {
            result = MenuResult::Close;
        } else if pressed {
            if let Some(pp) = ppos {
                let inside = rects.iter().any(|r| r.contains(pp)) || ignore.map(|r| r.contains(pp)).unwrap_or(false);
                if !inside {
                    result = MenuResult::Close;
                }
            }
        }
    }
    result
}
