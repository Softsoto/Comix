//! menu.rs - GTK2-style menus (menubar dropdowns, popups and submenus).

use egui::{pos2, vec2, Align2, Color32, Context, Id, Pos2, Rect, Sense};

use crate::gtk::{self, fg, sel_fg};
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
    // Added in 5.1 (features of MComix).
    ForwardTen,
    BackTen,
    NextArchive,
    PreviousArchive,
    NextDirectory,
    PreviousDirectory,
    FitSize,
    SaveAndQuit,
    Refresh,
    Minimize,
    CopyPage,
    SavePage,
    DeleteFile,
    Osd,
    InvertColors,
    /// Run the "Open with" command number n (0-based).
    OpenWith(usize),
    EditCommands,
    AutoRotate(u8),
    StatusField(u8),
    // Added in 5.2 (requests sent to MComix).
    Continuous,
    GoToPage,
    RandomPage,
    Print,
}

/// An action the user can give keyboard shortcuts to.
pub struct Binding {
    pub act: Act,
    /// Stable name used in the preferences file.
    pub name: &'static str,
    /// Label (msgid) shown in the shortcuts list.
    pub label: &'static str,
    pub defaults: &'static [&'static str],
}

macro_rules! b {
    ($act:expr, $name:literal, $label:literal, [$($k:literal),*]) => {
        Binding { act: $act, name: $name, label: $label, defaults: &[$($k),*] }
    };
}

/// Every action with a shortcut, in the order of the shortcuts list.
pub const BINDINGS: &[Binding] = &[
    b!(Act::NextPage, "next_page", "_Next page", ["PageDown"]),
    b!(Act::PreviousPage, "previous_page", "_Previous page", ["PageUp", "Backspace"]),
    b!(Act::FirstPage, "first_page", "_First page", ["Home"]),
    b!(Act::LastPage, "last_page", "_Last page", ["End"]),
    b!(Act::ForwardTen, "forward_ten", "Forward ten pages", ["Shift+PageDown"]),
    b!(Act::BackTen, "back_ten", "Back ten pages", ["Shift+PageUp"]),
    b!(Act::GoToPage, "go_to_page", "_Go to page...", ["Ctrl+G"]),
    b!(Act::RandomPage, "random_page", "_Random page", ["Ctrl+Shift+R"]),
    b!(Act::NextArchive, "next_archive", "Next archive", ["Ctrl+N"]),
    b!(Act::PreviousArchive, "previous_archive", "Previous archive", ["Ctrl+P"]),
    b!(Act::NextDirectory, "next_directory", "Next directory", ["Ctrl+Shift+N"]),
    b!(Act::PreviousDirectory, "previous_directory", "Previous directory", ["Ctrl+Shift+P"]),
    b!(Act::Slideshow, "slideshow", "Run _slideshow", ["Ctrl+S"]),
    b!(Act::ZoomIn, "zoom_in", "_Zoom in", ["Plus", "Equals"]),
    b!(Act::ZoomOut, "zoom_out", "Zoom _out", ["Minus"]),
    b!(Act::ZoomOriginal, "zoom_original", "O_riginal size", ["Ctrl+0"]),
    b!(Act::BestFit, "best_fit_mode", "_Best fit mode", ["B"]),
    b!(Act::FitWidth, "fit_width_mode", "Fit _width mode", ["W"]),
    b!(Act::FitHeight, "fit_height_mode", "Fit _height mode", ["H"]),
    b!(Act::FitSize, "fit_size_mode", "Fit to _size mode", ["S"]),
    b!(Act::FitManual, "fit_manual_mode", "M_anual zoom mode", ["A"]),
    b!(Act::Fullscreen, "fullscreen", "_Fullscreen", ["F", "F11"]),
    b!(Act::DoublePage, "double_page", "_Double page mode", ["D"]),
    b!(Act::Continuous, "continuous", "_Continuous mode (webtoon)", ["V"]),
    b!(Act::MangaMode, "manga_mode", "_Manga mode", ["M"]),
    b!(Act::Lens, "lens", "Magnifying _glass", ["G"]),
    b!(Act::EnhanceImage, "enhance_image", "_Enhance image...", ["E"]),
    b!(Act::InvertColors, "invert_colors", "_Invert colours", []),
    b!(Act::Rotate90, "rotate_90", "_Rotate 90 degrees CW", ["R"]),
    b!(Act::Rotate270, "rotate_270", "Rotat_e 90 degrees CCW", ["Shift+R"]),
    b!(Act::Rotate180, "rotate_180", "Rotate 180 de_grees", []),
    b!(Act::FlipHoriz, "flip_horiz", "Fli_p horizontally", []),
    b!(Act::FlipVert, "flip_vert", "Flip _vertically", []),
    b!(Act::KeepTransformation, "keep_transformation", "_Keep transformation", ["K"]),
    b!(Act::Menubar, "menubar", "_Menubar", ["Ctrl+M"]),
    b!(Act::Toolbar, "toolbar", "_Toolbar", []),
    b!(Act::Statusbar, "statusbar", "St_atusbar", []),
    b!(Act::Scrollbar, "scrollbar", "S_crollbars", []),
    b!(Act::Thumbnails, "thumbnails", "Th_umbnails", ["F9"]),
    b!(Act::HideAll, "hide_all", "H_ide all", ["I"]),
    b!(Act::Osd, "osd_panel", "Show page information", ["Tab"]),
    b!(Act::Open, "open", "_Open...", ["Ctrl+O"]),
    b!(Act::Library, "library", "_Library...", ["Ctrl+L"]),
    b!(Act::Refresh, "refresh_archive", "Re_fresh", ["Ctrl+R"]),
    b!(Act::Properties, "properties", "_Properties", ["Alt+Enter"]),
    b!(Act::Comments, "comments", "_View comments...", ["C"]),
    b!(Act::EditArchive, "edit_archive", "_Edit archive...", []),
    b!(Act::CopyPage, "copy_page", "_Copy page", ["Ctrl+C"]),
    b!(Act::SavePage, "extract_page", "_Save page as...", ["Ctrl+Shift+S"]),
    b!(Act::Print, "print", "_Print page...", []),
    b!(Act::DeleteFile, "delete", "Move to _trash...", ["Delete"]),
    b!(Act::AddBookmark, "add_bookmark", "_Add bookmark", ["Ctrl+D"]),
    b!(Act::EditBookmarks, "edit_bookmarks", "_Edit bookmarks...", ["Ctrl+B"]),
    b!(Act::Preferences, "preferences", "Pr_eferences", []),
    b!(Act::Minimize, "minimize", "Mi_nimize", ["N"]),
    b!(Act::Close, "close", "_Close", ["Ctrl+W"]),
    b!(Act::SaveAndQuit, "save_and_quit", "_Save and quit", ["Ctrl+Shift+Q"]),
    b!(Act::Quit, "quit", "_Quit", ["Ctrl+Q"]),
    b!(Act::OpenWith(0), "execute_command_1", "Run command 1", ["1"]),
    b!(Act::OpenWith(1), "execute_command_2", "Run command 2", ["2"]),
    b!(Act::OpenWith(2), "execute_command_3", "Run command 3", ["3"]),
    b!(Act::OpenWith(3), "execute_command_4", "Run command 4", ["4"]),
    b!(Act::OpenWith(4), "execute_command_5", "Run command 5", ["5"]),
    b!(Act::OpenWith(5), "execute_command_6", "Run command 6", ["6"]),
    b!(Act::OpenWith(6), "execute_command_7", "Run command 7", ["7"]),
    b!(Act::OpenWith(7), "execute_command_8", "Run command 8", ["8"]),
    b!(Act::OpenWith(8), "execute_command_9", "Run command 9", ["9"]),
];

/// A key with its modifiers, written like "Ctrl+Shift+N".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shortcut {
    pub key: egui::Key,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Shortcut {
    pub fn parse(s: &str) -> Option<Shortcut> {
        let mut sc = Shortcut { key: egui::Key::A, ctrl: false, shift: false, alt: false };
        let mut key = None;
        for part in s.split('+').map(str::trim) {
            match part.to_ascii_lowercase().as_str() {
                "ctrl" => sc.ctrl = true,
                "shift" => sc.shift = true,
                "alt" => sc.alt = true,
                "" => key = Some(egui::Key::Plus), // "Ctrl++"
                _ => key = Some(egui::Key::from_name(part)?),
            }
        }
        sc.key = key?;
        Some(sc)
    }

    /// Text stored in the preferences ("Ctrl+Shift+N").
    pub fn to_config(self) -> String {
        let mut s = String::new();
        for (on, m) in [(self.ctrl, "Ctrl+"), (self.shift, "Shift+"), (self.alt, "Alt+")] {
            if on {
                s.push_str(m);
            }
        }
        s.push_str(self.key.name());
        s
    }

    /// Text shown in menus.
    pub fn label(self) -> String {
        let k = match self.key {
            egui::Key::PageDown => "Page Down",
            egui::Key::PageUp => "Page Up",
            egui::Key::Plus => "+",
            egui::Key::Minus => "-",
            egui::Key::Equals => "=",
            egui::Key::Enter => "Return",
            k => k.name(),
        };
        let mut s = self.to_config();
        s.truncate(s.len() - self.key.name().len());
        s + k
    }

    /// Keys whose symbol needs Shift on some keyboards (+ on a US layout).
    fn shift_free(self) -> bool {
        use egui::Key::*;
        matches!(self.key, Plus | Minus | Equals | Colon | Comma | Period | Semicolon | Slash | Backslash | Questionmark | Exclamationmark | Quote)
    }

    pub fn matches(self, key: egui::Key, m: egui::Modifiers) -> bool {
        self.key == key && self.ctrl == m.command && self.alt == m.alt && (self.shift == m.shift || (!self.shift && self.shift_free()))
    }
}

/// The shortcuts in force: the defaults, with the user's changes.
#[derive(Clone, Default)]
pub struct Keymap {
    keys: Vec<(Act, Vec<Shortcut>)>,
}

impl Keymap {
    pub fn new(custom: &std::collections::BTreeMap<String, Vec<String>>) -> Self {
        let keys = BINDINGS
            .iter()
            .map(|b| {
                let list: Vec<String> = custom.get(b.name).cloned().unwrap_or_else(|| b.defaults.iter().map(|s| s.to_string()).collect());
                (b.act, list.iter().filter_map(|s| Shortcut::parse(s)).collect())
            })
            .collect();
        Keymap { keys }
    }

    pub fn lookup(&self, key: egui::Key, m: egui::Modifiers) -> Option<Act> {
        self.keys.iter().find(|(_, v)| v.iter().any(|s| s.matches(key, m))).map(|(a, _)| *a)
    }

    pub fn get(&self, act: Act) -> &[Shortcut] {
        self.keys.iter().find(|(a, _)| *a == act).map(|(_, v)| v.as_slice()).unwrap_or(&[])
    }

    /// The first shortcut of <act>, as shown in menus.
    pub fn accel(&self, act: Act) -> String {
        self.get(act).first().map(|s| s.label()).unwrap_or_default()
    }
}

/// Bind <sc> to the action <name> only (taking it from any other action),
/// writing the result in <custom> (the preferences).
pub fn rebind(custom: &mut std::collections::BTreeMap<String, Vec<String>>, name: &str, sc: Option<Shortcut>) -> Option<&'static str> {
    let km = Keymap::new(custom);
    let mut taken = None;
    if let Some(sc) = sc {
        for (b, (_, list)) in BINDINGS.iter().zip(&km.keys) {
            if b.name != name && list.contains(&sc) {
                let rest: Vec<String> = list.iter().filter(|s| **s != sc).map(|s| s.to_config()).collect();
                custom.insert(b.name.to_string(), rest);
                taken = Some(b.label);
            }
        }
    }
    custom.insert(name.to_string(), sc.map(|s| vec![s.to_config()]).unwrap_or_default());
    taken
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
            let l = gtk::look();
            let extra = if l.style == crate::theme::Style::Comic { l.shadow } else { 0.0 };
            let (mr, _) = ui.allocate_exact_size(size + vec2(extra, extra), Sense::click());
            let pa = ui.painter();
            let mr = gtk::popup_bg(pa, mr);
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
                        let fg = if hot { sel_fg() } else { fg() };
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
                        let fg = if hot { sel_fg() } else { fg() };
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
