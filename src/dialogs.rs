//! dialogs.rs - Secondary windows (preferences, properties, comments, image
//! enhancement, archive editor, bookmarks, about, thumbnail maintenance).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use egui::{pos2, vec2, Align2, Color32, ColorImage, Context, CornerRadius, Id, Key, Pos2, Rect, Sense, TextureHandle, TextureOptions, Ui, Vec2, ViewportBuilder, ViewportCommand, ViewportId};

use crate::app::{fmt1, format_mib, upload, wheel_steps, App};
use crate::archive::{self, ImageSource};
use crate::bookmarks::Bookmark;
use crate::filehandler::{Entry, FileHandler};
use crate::gtk::{self, shade, bg, fg};
use crate::i18n::{self, tr, trm};
use crate::icons::Icons;
use crate::imageops;
use crate::menu::{self, Act, Item, MenuResult, PopupState};
use crate::thumbnail::{self, CleanProgress};

pub const UV: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(1.0, 1.0) };

// --------------------------------------------------------------------------
// Generic helpers
// --------------------------------------------------------------------------

/// Show a GTK-like dialog window. Returns true when it should be closed
/// (window manager close button or Escape).
pub fn window(ctx: &Context, name: &str, title: &str, size: Vec2, resizable: bool, mut body: impl FnMut(&mut Ui)) -> bool {
    let id = ViewportId::from_hash_of(("comix", name));
    let mut b = ViewportBuilder::default().with_title(title).with_inner_size(size).with_resizable(resizable).with_icon(crate::icons::app_icon_data());
    b = if resizable { b.with_min_inner_size(vec2(320.0, 240.0)) } else { b.with_minimize_button(false).with_maximize_button(false) };
    ctx.show_viewport_immediate(id, b, |ui, _| {
        gtk::dialog_bg(ui);
        let inner = ui.max_rect().shrink(10.0);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
        body(&mut child);
        let focus = ui.ctx().memory(|m| m.focused().is_some());
        ui.input(|i| i.viewport().close_requested() || (!focus && i.key_pressed(Key::Escape)))
    })
}

/// Split <ui> into a content rect and a bottom row for the buttons.
pub fn with_actions(ui: &mut Ui, content: impl FnOnce(&mut Ui), left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) {
    let r = ui.max_rect();
    let c = Rect::from_min_max(r.min, pos2(r.right(), r.bottom() - 37.0));
    let a = Rect::from_min_max(pos2(r.left(), r.bottom() - 27.0), r.max);
    let mk = |r: Rect| egui::UiBuilder::new().max_rect(r).layout(egui::Layout::top_down(egui::Align::Min));
    content(&mut ui.new_child(mk(c)));
    gtk::action_area(&mut ui.new_child(mk(a)), left, right);
}

/// Vertically scrolled, framed white area. <body> paints inside the given
/// rect (already offset); returns the body's result.
pub fn scrolled<R>(ui: &mut Ui, id: Id, rect: Rect, bg: Color32, content_h: f32, step: f32, body: impl FnOnce(&mut Ui, Rect) -> R) -> R {
    let mut off: f32 = ui.ctx().data(|d| d.get_temp(id)).unwrap_or(0.0);
    let view = Rect::from_min_max(rect.min + vec2(1.0, 1.0), pos2(rect.right() - gtk::SCROLLBAR_W, rect.bottom() - 1.0));
    gtk::fill(ui.painter(), rect, bg);
    let hover = ui.is_enabled() && ui.ctx().pointer_hover_pos().is_some_and(|p| view.contains(p));
    if hover {
        off -= wheel_steps(ui.ctx()).y * step;
    }
    let sb = Rect::from_min_max(pos2(view.right(), rect.top()), rect.max);
    off = off.clamp(0.0, (content_h - view.height()).max(0.0));
    gtk::scrollbar(ui, id.with("sb"), sb, true, &mut off, content_h.max(view.height()), view.height(), 20.0);
    ui.ctx().data_mut(|d| d.insert_temp(id, off));
    let content = Rect::from_min_size(view.min - vec2(0.0, off), vec2(view.width(), content_h.max(view.height())));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(content).id_salt(id.with("c")));
    child.set_clip_rect(view.intersect(ui.clip_rect()));
    let r = body(&mut child, content);
    gtk::shadow_in(ui.painter(), rect);
    r
}

#[derive(Clone, Copy, PartialEq)]
pub enum Buttons {
    YesNo,
    OkCancel,
    Close,
}

/// gtk.MessageDialog, optionally with a text entry.
pub struct Msg<A> {
    pub icon: &'static str,
    pub primary: String,
    pub secondary: String,
    pub buttons: Buttons,
    pub entry: Option<String>,
    /// Hide what is typed in the entry (passwords).
    pub secret: bool,
    /// A check box below the entry ("Remember the password").
    pub check: Option<(String, bool)>,
    pub action: A,
}

impl<A> Msg<A> {
    pub fn new(icon: &'static str, primary: String, secondary: String, buttons: Buttons, action: A) -> Self {
        Msg { icon, primary, secondary, buttons, entry: None, secret: false, check: None, action }
    }
}

/// Returns Some(accepted) once answered.
pub fn show_message<A>(ctx: &Context, icons: &Icons, m: &mut Msg<A>) -> Option<bool> {
    let mut answer = None;
    let w = 440.0;
    let h2 = ctx.fonts_mut(|f| f.layout(m.secondary.clone(), gtk::font(), fg(), w - 80.0).size().y);
    let h1 = ctx.fonts_mut(|f| f.layout(m.primary.clone(), gtk::font_sized(15.0, true), fg(), w - 80.0).size().y);
    let comic = gtk::style() == crate::theme::Style::Comic;
    // The comic style shouts a sound word over the message, said in a balloon.
    let shout = if comic {
        Some(match m.icon {
            "dialog-warning" => tr("WATCH OUT!"),
            "dialog-error" => tr("CRASH!"),
            "dialog-question" => tr("HUH?"),
            _ => tr("PSST!"),
        })
    } else {
        None
    };
    let size = vec2(w, h1 + h2 + if m.entry.is_some() { 35.0 } else { 0.0 } + if m.check.is_some() { 28.0 } else { 0.0 } + 90.0 + if comic { 52.0 } else { 0.0 });
    let closed = window(ctx, "message", "Comix", size, false, |ui| {
        let mut enter = false;
        with_actions(
            ui,
            |ui| {
                let r = ui.max_rect();
                if let Some(t) = icons.get(m.icon) {
                    let top = if comic { 48.0 } else { 4.0 };
                    ui.painter().image(t.id(), Rect::from_min_size(r.min + vec2(4.0, top), vec2(32.0, 32.0)), UV, Color32::WHITE);
                }
                if let Some(s) = &shout {
                    let l = gtk::look();
                    gtk::outlined_text(ui.painter(), r.min + vec2(50.0, 0.0), Align2::LEFT_TOP, s, gtk::font_heading(28.0), l.accent, l.ink, 2.0);
                    ui.add_space(40.0);
                }
                let balloon = ui.painter().add(egui::Shape::Noop);
                ui.horizontal_top(|ui| {
                    ui.add_space(50.0);
                    let col = ui.vertical(|ui| {
                        gtk::wrapped_label(ui, &m.primary, gtk::font_sized(15.0, true), w - 80.0);
                        ui.add_space(6.0);
                        gtk::wrapped_label(ui, &m.secondary, gtk::font(), w - 80.0);
                        if let Some(e) = &mut m.entry {
                            ui.add_space(6.0);
                            let resp = gtk::entry_ex(ui, "msg-entry", e, w - 80.0, m.secret);
                            let init = Id::unique("msg-entry-init");
                            if !ui.ctx().data(|d| d.get_temp::<bool>(init)).unwrap_or(false) {
                                resp.request_focus();
                                ui.ctx().data_mut(|d| d.insert_temp(init, true));
                            }
                            enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                        }
                        if let Some((label, on)) = &mut m.check {
                            ui.add_space(4.0);
                            let _ = gtk::check(ui, on, label, true);
                        }
                    });
                    if comic {
                        let l = gtk::look();
                        let body = col.response.rect.expand2(vec2(12.0, 8.0));
                        let tail = pos2(r.left() + 36.0, r.top() + 64.0);
                        ui.painter().set(balloon, egui::Shape::Vec(gtk::balloon_shapes(body, tail, l.base, l.ink, l.line)));
                    }
                });
            },
            |_| {},
            |ui| {
                let (yes, no) = match m.buttons {
                    Buttons::YesNo => (Some(tr("Yes")), tr("No")),
                    Buttons::OkCancel => (Some(tr("OK")), tr("Cancel")),
                    Buttons::Close => (None, trm("_Close")),
                };
                if let Some(y) = yes {
                    if gtk::button(ui, None, &y, true).clicked() {
                        answer = Some(true);
                    }
                }
                if gtk::button(ui, None, &no, true).clicked() {
                    answer = Some(false);
                }
            },
        );
        if enter {
            answer = Some(true);
        }
    });
    if closed && answer.is_none() {
        answer = Some(false);
    }
    if answer.is_some() {
        ctx.data_mut(|d| d.remove::<bool>(Id::unique("msg-entry-init")));
    }
    answer
}

// --------------------------------------------------------------------------
// Dialog state
// --------------------------------------------------------------------------

pub enum MainMsg {
    ClearBookmarks,
    Info,
    /// Password for the archive, then open it at the page.
    Password(std::path::PathBuf, i64),
    DeleteFile(std::path::PathBuf),
}

pub const PREFS_TAB_SHORTCUTS: usize = 3;
pub const PREFS_TAB_OPENWITH: usize = 4;

struct PropPage {
    tab: String,
    thumb: Option<TextureHandle>,
    thumb_img: image::RgbaImage,
    name: String,
    main: Vec<String>,
    secondary: Vec<(String, String)>,
    /// Longer text shown wrapped below the rows (the summary of the comic).
    wrap: String,
}

struct EditImg {
    src: ImageSource,
    tex: TextureHandle,
}

enum Loaded {
    Image(ImageSource, ColorImage),
    Other(ImageSource),
    Failed,
    Done,
}

struct EditState {
    tab: usize,
    images: Vec<EditImg>,
    others: Vec<ImageSource>,
    sel: BTreeSet<usize>,
    sel_other: Option<usize>,
    rx: crossbeam_channel::Receiver<Loaded>,
    loading: bool,
    failed: usize,
    drag: Option<usize>,
    menu: Option<(Pos2, PopupState)>,
    saving: Option<crossbeam_channel::Receiver<Result<(), String>>>,
}

struct Maint {
    count: usize,
    size: u64,
    run: Option<Arc<Mutex<CleanProgress>>>,
}

#[derive(Default)]
pub struct Dialogs {
    pub histogram_dirty: bool,
    pub lens_by_middle: bool,
    pub main_area_rect: Option<Rect>,
    prefs_open: bool,
    prefs_tab: usize,
    ext_buf: Option<String>,
    props: Option<(usize, Vec<PropPage>)>,
    comments: Option<(usize, Vec<(String, String)>)>,
    enhance_open: bool,
    hist_tex: Option<TextureHandle>,
    edit: Option<EditState>,
    start_edit: bool,
    bm: Option<(Vec<Bookmark>, Option<usize>)>,
    bm_start: bool,
    about: Option<usize>,
    logo: Option<TextureHandle>,
    maint: Option<Maint>,
    pub msg: Option<Msg<MainMsg>>,
    /// Shortcuts tab: the action waiting for a key, and the selected row.
    capture: Option<usize>,
    key_sel: Option<usize>,
    key_note: String,
    /// "Go to page": the page in the spin box and its thumbnail.
    goto: Option<(f64, Option<(usize, TextureHandle)>)>,
    /// The skin being edited, and the theme to go back to on Cancel.
    skin: Option<(crate::theme::Theme, crate::theme::Theme)>,
}

impl Dialogs {
    pub fn is_modal_open(&self) -> bool {
        self.msg.is_some() || self.edit.is_some() || self.bm.is_some() || self.goto.is_some() || self.skin.is_some()
    }

    /// Open the skin editor on <t> (a copy of a theme to start from).
    pub fn open_skin_editor(&mut self, t: crate::theme::Theme) {
        let before = (*crate::theme::current()).clone();
        self.skin = Some((t, before));
    }

    pub fn skin_editor_open(&self) -> bool {
        self.skin.is_some()
    }

    /// The skin in the editor (tests change it as the widgets would).
    #[cfg(test)]
    pub fn skin_mut(&mut self) -> Option<&mut crate::theme::Theme> {
        self.skin.as_mut().map(|s| &mut s.0)
    }

    pub fn open_goto(&mut self, page: usize) {
        self.goto = Some((page as f64, None));
    }

    pub fn goto_open(&self) -> bool {
        self.goto.is_some()
    }

    /// The page in the "Go to page" box (tests type it there).
    #[cfg(test)]
    pub fn set_goto_page(&mut self, p: f64) {
        if let Some(g) = &mut self.goto {
            g.0 = p;
        }
    }

    pub fn open_prefs_tab(&mut self, tab: usize) {
        self.prefs_open = true;
        self.prefs_tab = tab;
    }

    pub fn on_file_changed(&mut self) {
        self.props = None;
        self.comments = None;
        self.histogram_dirty = true;
        self.hist_tex = None;
    }

    pub fn open(&mut self, act: Act, fh: &FileHandler) {
        match act {
            Act::Preferences => self.prefs_open = true,
            Act::EnhanceImage => {
                self.enhance_open = true;
                self.histogram_dirty = true;
            }
            Act::About => self.about = Some(0),
            Act::Properties => self.props = Some((0, build_properties(fh))),
            Act::Comments => {
                let v = (1..=fh.get_number_of_comments())
                    .map(|n| {
                        let name = fh.get_comment_name(n);
                        let text = fh.get_comment_bytes(n).map(|b| decode_text(&b)).unwrap_or_else(|| fmt1("Could not read %s", &name));
                        (name, text)
                    })
                    .collect();
                self.comments = Some((0, v));
            }
            Act::ThumbnailMaintenance => {
                let (count, size) = thumbnail::count(&thumbnail::thumb_base());
                self.maint = Some(Maint { count, size, run: None });
            }
            Act::EditArchive => self.start_edit = true,
            Act::EditBookmarks => self.bm_start = true,
            Act::ClearBookmarks => {
                self.msg = Some(Msg {
                    icon: "dialog-question",
                    primary: tr("Clear all bookmarks?"),
                    secondary: tr("All stored bookmarks will be removed. Are you sure that you want to continue?"),
                    buttons: Buttons::YesNo,
                    entry: None,
                    secret: false,
                    check: None,
                    action: MainMsg::ClearBookmarks,
                })
            }
            _ => {}
        }
    }
}

/// UTF-8 (with or without BOM), UTF-16 with BOM, otherwise Latin-1.
pub fn decode_text(b: &[u8]) -> String {
    let s = if let Some(r) = b.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        String::from_utf8_lossy(r).into_owned()
    } else if b.starts_with(&[0xFF, 0xFE]) || b.starts_with(&[0xFE, 0xFF]) {
        let le = b[0] == 0xFF;
        let u: Vec<u16> = b[2..].chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
        String::from_utf16_lossy(&u)
    } else {
        String::from_utf8(b.to_vec()).unwrap_or_else(|_| b.iter().map(|&c| c as char).collect())
    };
    s.replace("\r\n", "\n").replace('\t', "        ")
}

fn file_times(path: &Path) -> Vec<(String, String)> {
    let mut v = vec![(tr("Location"), path.parent().map(|p| p.display().to_string()).unwrap_or_default())];
    if let Ok(m) = std::fs::metadata(path) {
        let f = |t: std::io::Result<std::time::SystemTime>| t.map(|t| chrono::DateTime::<chrono::Local>::from(t).format("%Y-%m-%d, %H:%M:%S").to_string()).unwrap_or_default();
        v.push((tr("Accessed"), f(m.accessed())));
        v.push((tr("Modified"), f(m.modified())));
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            v.push((tr("Permissions"), format!("{:04o}", m.mode() & 0o7777)));
            let uid = m.uid().to_string();
            let name = std::fs::read_to_string("/etc/passwd")
                .ok()
                .and_then(|p| p.lines().find(|l| l.split(':').nth(2) == Some(&uid)).and_then(|l| l.split(':').next().map(String::from)));
            v.push((tr("Owner"), name.unwrap_or(uid)));
        }
    }
    v
}

fn build_properties(fh: &FileHandler) -> Vec<PropPage> {
    let mut pages = Vec::new();
    let thumb = |page: usize| imageops::add_border(&imageops::make_thumbnail(&fh.get_page(page), 200, 128, 0), 1, [0, 0, 0, 255]);
    let base = fh.get_path_to_base();
    if let (Some(t), Some(b)) = (fh.archive_type, &base) {
        pages.push(PropPage {
            tab: tr("Archive"),
            thumb: None,
            thumb_img: thumb(1),
            name: fh.get_pretty_current_filename(),
            main: vec![
                fmt1("%d pages", &fh.get_number_of_pages()),
                fmt1("%d comments", &fh.get_number_of_comments()),
                archive::get_name(t),
                format_mib(std::fs::metadata(b).map(|m| m.len()).unwrap_or(0)),
            ],
            secondary: file_times(b),
            wrap: String::new(),
        });
    }
    if let Some(ci) = fh.comic_info() {
        let mut main = Vec::new();
        if !ci.date.is_empty() {
            main.push(ci.date.clone());
        }
        if let Some(n) = ci.page_count {
            main.push(fmt1("%d pages", &n));
        }
        if ci.right_to_left {
            main.push(tr("Read from right to left (manga)"));
        }
        pages.push(PropPage {
            tab: tr("Comic"),
            thumb: None,
            thumb_img: thumb(1),
            name: ci.heading().unwrap_or_else(|| fh.get_pretty_current_filename()),
            main,
            secondary: ci.fields.iter().map(|(k, v)| (tr(k), v.clone())).collect(),
            wrap: ci.summary.clone(),
        });
    }
    let cur = fh.get_current_page();
    let d = fh.get_page(cur);
    let size = fh.page_bytes(cur).map(|b| b.len()).unwrap_or(0);
    let secondary = match fh.get_page_entry(cur) {
        Some(Entry::Disk(p)) => file_times(&p),
        // Inside an archive: show its path within the archive.
        Some(Entry::InArchive(n)) => vec![(tr("Location"), format!("{}/{}", fh.get_pretty_current_filename(), n))],
        None => vec![],
    };
    pages.push(PropPage {
        tab: tr("Image"),
        thumb: None,
        thumb_img: thumb(cur),
        name: fh.get_page_name(cur).rsplit('/').next().unwrap_or_default().to_string(),
        main: vec![format!("{}x{} px", d.img.width(), d.img.height()), d.format_name.clone(), format!("{:.1} KiB", size as f64 / 1024.0)],
        secondary,
        wrap: String::new(),
    });
    pages
}

impl App {
    pub fn show_dialogs(&mut self, ctx: &Context) {
        self.dlg_prefs(ctx);
        self.dlg_properties(ctx);
        self.dlg_comments(ctx);
        self.dlg_enhance(ctx);
        self.dlg_edit(ctx);
        self.dlg_bookmarks(ctx);
        self.dlg_goto(ctx);
        self.dlg_skin(ctx);
        self.dlg_about(ctx);
        self.dlg_maintenance(ctx);
        if let Some(mut m) = self.dialogs.msg.take() {
            match show_message(ctx, &self.icons, &mut m) {
                Some(true) => match m.action {
                    MainMsg::ClearBookmarks => {
                        self.bookmarks.bookmarks.clear();
                        self.bookmarks.save();
                    }
                    MainMsg::Password(path, page) => {
                        let pw = m.entry.as_deref().unwrap_or_default();
                        archive::set_password(&path, pw);
                        if m.check.as_ref().is_some_and(|c| c.1) {
                            crate::secrets::remember(&path, pw);
                        } else {
                            crate::secrets::forget(&path);
                        }
                        self.open_file_at(&path, page);
                    }
                    MainMsg::DeleteFile(path) => self.delete_file(&path),
                    MainMsg::Info => {}
                },
                Some(false) => {}
                None => self.dialogs.msg = Some(m),
            }
        }
    }

    // ------------------------------------------------------------------
    fn dlg_prefs(&mut self, ctx: &Context) {
        if !self.dialogs.prefs_open {
            return;
        }
        let tabs = [tr("Appearance"), tr("Behaviour"), tr("Display"), tr("Shortcuts"), tr("Open with"), tr("Advanced")];
        let mut tab = self.dialogs.prefs_tab;
        let icons = self.icons.clone();
        let mut close = false;
        close |= window(ctx, "prefs", &tr("Preferences"), vec2(640.0, 720.0), false, |ui| {
            let mut c = false;
            with_actions(
                ui,
                |ui| {
                    gtk::notebook(ui, "prefs", &tabs, &mut tab, |ui, t| {
                        let r = ui.max_rect().shrink(12.0);
                        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::top_down(egui::Align::Min)));
                        ui.spacing_mut().item_spacing.y = 4.0;
                        match t {
                            0 => self.prefs_appearance(&mut ui),
                            1 => self.prefs_behaviour(&mut ui),
                            2 => self.prefs_display(&mut ui),
                            PREFS_TAB_SHORTCUTS => self.prefs_shortcuts(&mut ui),
                            PREFS_TAB_OPENWITH => self.prefs_openwith(&mut ui),
                            _ => self.prefs_advanced(&mut ui),
                        }
                    })
                },
                |_| {},
                |ui| c = gtk::button(ui, icons.get("stop"), &trm("_Close"), true).clicked(),
            );
            close |= c;
        });
        self.dialogs.prefs_tab = tab;
        if close {
            self.commit_extensions();
            self.dialogs.prefs_open = false;
            self.dialogs.capture = None;
            self.prefs.save();
        }
    }

    /// "Shortcuts" tab: every action with its keys. Double click (or
    /// "Change") waits for a key; Backspace there clears the shortcut.
    fn prefs_shortcuts(&mut self, ui: &mut Ui) {
        let r = ui.max_rect();
        let rh = 22.0;
        let list = Rect::from_min_max(r.min, pos2(r.right(), r.bottom() - 70.0));
        let (sel, capture) = (self.dialogs.key_sel, self.dialogs.capture);
        let mut pick = None;
        let mut start = None;
        let kw = 190.0;
        scrolled(ui, Id::unique("keys-list"), list, gtk::base(), menu::BINDINGS.len() as f32 * rh, 44.0, |ui, cr| {
            for (i, b) in menu::BINDINGS.iter().enumerate() {
                let rr = Rect::from_min_size(cr.min + vec2(0.0, i as f32 * rh), vec2(cr.width(), rh));
                if !rr.intersects(ui.clip_rect()) {
                    continue;
                }
                let resp = ui.interact(rr, Id::unique(("key", i)), Sense::click());
                if resp.double_clicked() {
                    start = Some(i);
                } else if resp.clicked() {
                    pick = Some(i);
                }
                let on = sel == Some(i);
                list_row_bg(ui, rr, i, on);
                let fg = if on { gtk::sel_fg() } else { fg() };
                let label = trm(b.label).trim_end_matches("...").to_string();
                let label = gtk::ellipsize_middle(&ui.ctx().clone(), &label, &gtk::font(), rr.width() - kw - 16.0);
                ui.painter().text(pos2(rr.left() + 6.0, rr.center().y), Align2::LEFT_CENTER, label, gtk::font(), fg);
                let keys = if capture == Some(i) {
                    tr("Press a key...")
                } else {
                    self.keymap.get(b.act).iter().map(|s| s.label()).collect::<Vec<_>>().join(", ")
                };
                let f = if capture == Some(i) { gtk::font_italic() } else { gtk::font() };
                ui.painter().text(pos2(rr.right() - kw, rr.center().y), Align2::LEFT_CENTER, keys, f, fg);
            }
        });
        if let Some(i) = pick {
            self.dialogs.key_sel = Some(i);
            self.dialogs.capture = None;
        }
        if let Some(i) = start {
            self.dialogs.key_sel = Some(i);
            self.dialogs.capture = Some(i);
            self.dialogs.key_note.clear();
        }
        // Waiting for a key.
        if let Some(i) = self.dialogs.capture {
            let pressed = ui.input(|inp| {
                inp.events.iter().find_map(|e| match e {
                    egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
                    _ => None,
                })
            });
            if let Some((key, m)) = pressed {
                let b = &menu::BINDINGS[i];
                let sc = match key {
                    egui::Key::Escape => None,
                    egui::Key::Backspace if !m.any() => Some(None),
                    k => Some(Some(menu::Shortcut { key: k, ctrl: m.command, shift: m.shift, alt: m.alt })),
                };
                if let Some(sc) = sc {
                    let taken = menu::rebind(&mut self.prefs.keybindings, b.name, sc);
                    self.dialogs.key_note = match taken {
                        Some(l) => fmt1("The key was taken from \"%s\".", &trm(l).trim_end_matches("...")),
                        None => String::new(),
                    };
                    self.keymap = menu::Keymap::new(&self.prefs.keybindings);
                }
                self.dialogs.capture = None;
            }
        }
        let bar = Rect::from_min_max(pos2(r.left(), list.bottom() + 8.0), r.max);
        let mut bui = ui.new_child(egui::UiBuilder::new().max_rect(bar).layout(egui::Layout::top_down(egui::Align::Min)));
        bui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let s = self.dialogs.key_sel;
            if gtk::button(ui, self.icons.get("edit"), &tr("Change..."), s.is_some()).clicked() {
                self.dialogs.capture = s;
                self.dialogs.key_note.clear();
            }
            if gtk::button(ui, self.icons.get("remove"), &tr("Remove"), s.is_some()).clicked() {
                if let Some(i) = s {
                    menu::rebind(&mut self.prefs.keybindings, menu::BINDINGS[i].name, None);
                    self.keymap = menu::Keymap::new(&self.prefs.keybindings);
                }
            }
            if gtk::button(ui, self.icons.get("clear"), &tr("Reset all"), !self.prefs.keybindings.is_empty()).clicked() {
                self.prefs.keybindings.clear();
                self.keymap = menu::Keymap::new(&self.prefs.keybindings);
                self.dialogs.key_note.clear();
            }
        });
        let note = if self.dialogs.key_note.is_empty() { tr("Double click an action to give it another key.") } else { self.dialogs.key_note.clone() };
        bui.add_space(4.0);
        gtk::wrapped_label(&mut bui, &note, gtk::font_italic(), bar.width());
    }

    /// "Open with" tab: up to nine commands run with the keys 1-9.
    fn prefs_openwith(&mut self, ui: &mut Ui) {
        let w = ui.max_rect().width();
        gtk::wrapped_label(ui, &tr("Commands to open the current page with other programs. They are in the \"Open with\" menu and run with the keys 1 to 9."), gtk::font(), w);
        ui.add_space(4.0);
        gtk::wrapped_label(ui, &tr("%f is the image file, %a the archive and %d its folder. Without any of them the image is added at the end."), gtk::font_italic(), w);
        ui.add_space(10.0);
        let mut remove = None;
        let lw = 150.0;
        ui.horizontal(|ui| {
            ui.add_space(24.0);
            gtk::bold_label(ui, &tr("Name"));
            ui.add_space(lw - 30.0);
            gtk::bold_label(ui, &tr("Command"));
        });
        let n = self.prefs.openwith_commands.len();
        for i in 0..n {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                gtk::label(ui, &format!("{}.", i + 1));
                let (label, cmd) = &mut self.prefs.openwith_commands[i];
                gtk::entry(ui, ("ow-label", i), label, lw);
                gtk::entry(ui, ("ow-cmd", i), cmd, (w - lw - 140.0).max(120.0));
                if gtk::button(ui, self.icons.get("remove"), &tr("Remove"), true).clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            self.prefs.openwith_commands.remove(i);
        }
        ui.add_space(8.0);
        if gtk::button(ui, self.icons.get("add"), &tr("Add command"), n < 9).clicked() {
            let example = if cfg!(windows) { ("Paint", "mspaint %f") } else { ("GIMP", "gimp %f") };
            let e = if n == 0 { (example.0.to_string(), example.1.to_string()) } else { (String::new(), String::new()) };
            self.prefs.openwith_commands.push(e);
        }
    }

    fn commit_extensions(&mut self) {
        if let Some(b) = self.dialogs.ext_buf.take() {
            self.prefs.comment_extensions = b.split(',').map(|e| e.trim().trim_start_matches('.').to_string()).filter(|e| !e.is_empty()).collect();
        }
    }

    fn prefs_appearance(&mut self, ui: &mut Ui) {
        let themes = crate::theme::all();
        let mut chosen = None;
        let mut chosen_theme: Option<crate::theme::Theme> = None;
        gtk::section(ui, &tr("Theme"), |ui| {
            let names: Vec<String> = themes.iter().map(|t| t.name.clone()).collect();
            let mut i = themes.iter().position(|t| t.id == self.prefs.theme).unwrap_or(0);
            gtk::split_row(ui, 220.0, |ui| { let _ = gtk::label(ui, &format!("{}:", tr("Theme"))); }, |ui| {
                if gtk::combo(ui, "theme", &mut i, &names, 220.0) {
                    chosen = Some(i);
                }
            });
        });
        // Skins: make one from the current theme, bring one, give one away.
        let cur = themes.iter().find(|t| t.id == self.prefs.theme).cloned().unwrap_or_default();
        let is_skin = cur.id.starts_with("skin:");
        let (mut create, mut import, mut export, mut delete) = (false, false, false, false);
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.spacing_mut().item_spacing.x = 6.0;
            create = gtk::button(ui, self.icons.get("edit"), &tr(if is_skin { "Edit skin..." } else { "Create skin..." }), true).clicked();
            import = gtk::button(ui, self.icons.get("open"), &tr("Import..."), true).clicked();
            export = gtk::button(ui, self.icons.get("save-as"), &tr("Export..."), true).clicked();
            delete = gtk::button(ui, self.icons.get("delete"), &tr("Delete"), is_skin).clicked();
        });
        ui.add_space(6.0);
        if create {
            let mut t = cur.clone();
            if !is_skin {
                t.name = format!("{} ({})", cur.name, tr("mine"));
                t.author = String::new();
            }
            self.dialogs.open_skin_editor(t);
        }
        if import {
            if let Some(p) = rfd::FileDialog::new().set_title(tr("Import...")).add_filter("Comix", &[crate::theme::SKIN_EXT]).pick_file() {
                match crate::theme::import_skin(&p) {
                    Some(t) => chosen_theme = Some(t),
                    None => self.set_message(fmt1("%s is not a skin of Comix.", &p.display())),
                }
            }
        }
        if export {
            let stem = crate::theme::file_stem_for(&cur.name);
            if let Some(p) = rfd::FileDialog::new().set_title(tr("Export...")).set_file_name(format!("{stem}.{}", crate::theme::SKIN_EXT)).add_filter("Comix", &[crate::theme::SKIN_EXT]).save_file() {
                let dir = p.parent().map(|d| d.to_path_buf()).unwrap_or_default();
                let mut t = cur.clone();
                t.name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or(t.name);
                if let Err(e) = crate::theme::save_skin(&t, &dir) {
                    self.set_message(format!("{}: {e}", fmt1("Could not save %s", &p.display())));
                }
            }
        }
        if delete && is_skin {
            let path = crate::theme::skins_dir().join(format!("{}.{}", cur.id.trim_start_matches("skin:"), crate::theme::SKIN_EXT));
            let _ = trash::delete(&path);
            chosen_theme = Some(crate::theme::Theme::default());
        }
        if let Some(i) = chosen {
            chosen_theme = Some(themes[i].clone());
        }
        if let Some(t) = chosen_theme {
            self.prefs.theme = t.id.clone();
            // Each theme brings its own background for the pages.
            let v = t.look.viewer_bg;
            self.prefs.bg_colour = (v.r() as u16 * 257, v.g() as u16 * 257, v.b() as u16 * 257);
            crate::theme::apply(ui.ctx(), &t);
            self.draw_image(false, false);
        }
        gtk::section(ui, &tr("Background"), |ui| {
            let mut c = self.prefs.bg_rgb8();
            let (mut changed, mut picked) = (false, false);
            gtk::split_row(
                ui,
                80.0,
                |ui| {
                    let r = gtk::radio(ui, !self.prefs.smart_bg, &format!("{}:", tr("Use this colour as background")), true);
                    if r.on_hover_text(tr("Always use this selected colour as the background colour.")).clicked() {
                        self.prefs.smart_bg = false;
                        changed = true;
                    }
                },
                |ui| picked = color_button(ui, &mut c),
            );
            let r = gtk::radio(ui, self.prefs.smart_bg, &tr("Use dynamic background colour."), true);
            if r.on_hover_text(tr("Automatically pick a background colour that fits the viewed image.")).clicked() {
                self.prefs.smart_bg = true;
                changed = true;
            }
            if changed || picked {
                self.prefs.bg_colour = (c[0] as u16 * 257, c[1] as u16 * 257, c[2] as u16 * 257);
                self.refresh_bg();
            }
        });
        gtk::section(ui, &tr("Thumbnails"), |ui| {
            let mut v = self.prefs.thumbnail_size as f64;
            if spin_row(ui, "Thumbnail size (in pixels)", "", &mut v, 20.0, 128.0, 1.0, 0, 80.0) {
                self.prefs.thumbnail_size = v as u32;
                self.thumbbar_clear();
                self.draw_image(false, false);
            }
            if gtk::check(ui, &mut self.prefs.show_page_numbers_on_thumbnails, &tr("Show page numbers on thumbnails."), true).changed() {
                self.thumbbar_clear();
            }
        });
        gtk::section(ui, &tr("Magnifying Glass"), |ui| {
            let mut v = self.prefs.lens_size as f64;
            if spin_row(ui, "Magnifying glass size (in pixels)", "Set the size of the magnifying glass. It is a square with a side of this many pixels.", &mut v, 50.0, 400.0, 1.0, 0, 80.0) {
                self.prefs.lens_size = v as u32;
            }
            let mut v = self.prefs.lens_magnification as f64;
            if spin_row(ui, "Magnification factor", "Set the magnification factor of the magnifying glass.", &mut v, 1.1, 10.0, 0.1, 1, 80.0) {
                self.prefs.lens_magnification = v as f32;
            }
        });
        let mut redraw = false;
        gtk::section(ui, &tr("Image scaling"), |ui| {
            let mut v = self.prefs.fit_to_size_height as f64;
            if spin_row(ui, "Height in fit to size mode (in pixels)", "Pages are scaled to this height in fit to size mode, unless a width is set.", &mut v, 10.0, 20000.0, 10.0, 0, 90.0) {
                self.prefs.fit_to_size_height = v as u32;
                redraw = true;
            }
            let mut v = self.prefs.fit_to_size_width as f64;
            if spin_row(ui, "Width in fit to size mode (0 = use the height)", "Pages are scaled to this width in fit to size mode. With 0 the height above is used.", &mut v, 0.0, 20000.0, 10.0, 0, 90.0) {
                self.prefs.fit_to_size_width = v as u32;
                redraw = true;
            }
            redraw |= check_tip(ui, &mut self.prefs.stretch, "Stretch small images.", "Stretch images to a size that is larger than their original size if the current zoom mode requests it. If this preference is unset, images are never scaled to be larger than their original size.");
        });
        gtk::section(ui, &tr("Images"), |ui| {
            redraw |= check_tip(ui, &mut self.prefs.animation, "Play animated images.", "Play animated GIF, WebP and PNG images. Otherwise only their first frame is shown.");
            redraw |= check_tip(ui, &mut self.prefs.checkered_bg_for_transparent_images, "Use checkered background for transparent images.", "Use a grey checkered background for transparent images. If this preference is unset, the background is plain white instead.");
        });
        if redraw {
            self.draw_image(false, false);
        }
    }

    fn prefs_behaviour(&mut self, ui: &mut Ui) {
        let p = &mut self.prefs;
        let mut redraw = false;
        gtk::section(ui, &tr("Scroll"), |ui| {
            check_tip(ui, &mut p.smart_space_scroll, "Use smart space key scrolling.", "Use smart scrolling with the space key. Normally the space key scrolls only right down (or up when shift is pressed), but with this preference set it also scrolls sideways and so tries to follow the natural reading order of the comic book.");
            check_tip(ui, &mut p.flip_with_wheel, "Flip pages when scrolling off the edges of the page.", "Flip pages when scrolling \"off the page\" with the scroll wheel or with the arrow keys. It takes three consecutive \"steps\" with the scroll wheel or the arrow keys for the pages to be flipped.");
            check_tip(ui, &mut p.double_click_fullscreen, "Double click to enter or leave fullscreen.", "A double click on the page switches fullscreen on or off. A single click then turns the page a moment later, once it cannot be a double click.");
        });
        gtk::section(ui, &tr("Double page mode"), |ui| {
            check_tip(ui, &mut p.double_step_in_double_page_mode, "Flip two pages in double page mode.", "Flip two pages, instead of one, each time we flip pages in double page mode.");
            redraw |= check_tip(ui, &mut p.no_double_page_for_wide_images, "Show only one wide image in double page mode.", "Display only one image in double page mode, if the image's width exceeds its height. The result of this is that scans that span two pages are displayed properly (i.e. alone) also in double page mode.");
            redraw |= check_tip(ui, &mut p.show_first_page_alone, "Show the first page alone in double page mode.", "Show the cover alone, so the following pages are paired like in the printed book.");
            let mut v = p.space_between_two_pages as f64;
            if spin_row(ui, "Space between the two pages (in pixels)", "", &mut v, 0.0, 200.0, 1.0, 0, 80.0) {
                p.space_between_two_pages = v as u32;
                redraw = true;
            }
        });
        gtk::section(ui, &tr("Files"), |ui| {
            check_tip(ui, &mut p.auto_open_next_archive, "Automatically open the next archive.", "Automatically open the next archive in the directory when flipping past the last page, or the previous archive when flipping past the first page.");
            check_tip(ui, &mut p.auto_open_next_directory, "Automatically open the next directory.", "When there are no more archives or images, go on with the first one of the next directory (or the last one of the previous directory).");
            check_tip(ui, &mut p.store_last_read_page, "Remember the last page of each archive.", "Continue reading an archive at the page where it was left the last time.");
            check_tip(ui, &mut p.auto_add_to_recent, "Add opened archives to the \"Recent\" collection.", "Put every archive opened in the \"Recent\" collection of the library, adding it to the library if it is not there.");
            check_tip(ui, &mut p.auto_load_last_file, "Automatically open the last viewed file on startup.", "Automatically open, on startup, the file that was open when Comix was last closed.");
            check_tip(ui, &mut p.store_recent_file_info, "Store information about recently opened files.", "Add information about all files opened from within Comix to the shared recent files list.");
            check_tip(ui, &mut p.create_thumbnails, "Store thumbnails for opened files.", "Store thumbnails for opened files according to the freedesktop.org specification. These thumbnails are shared by many other applications, such as most file managers.");
        });        let p = &mut self.prefs;
        gtk::section(ui, &tr("Sorting"), |ui| {
            let items = [tr("Name"), tr("Size"), tr("Date modified")];
            let mut s = p.sort_by as usize;
            gtk::split_row(ui, 180.0, |ui| { let _ = gtk::label(ui, &format!("{}:", tr("Sort files by"))); }, |ui| { if gtk::combo(ui, "sort", &mut s, &items, 180.0) { p.sort_by = s as u8; } });
            check_tip(ui, &mut p.sort_descending, "Sort in descending order.", "");
            check_tip(ui, &mut p.archive_sort_literal, "Sort pages in archives literally.", "Sort the pages of archives character by character (page10 before page2) instead of by their numbers.");
        });
        gtk::section(ui, &tr("Keyboard"), |ui| {
            check_tip(ui, &mut p.escape_quits, "Quit Comix with the Escape key.", "Close Comix with Escape when it is not in fullscreen.");
        });
        if redraw {
            self.draw_image(false, false);
        }
    }

    /// "Advanced" tab (5.2): window, temporary files, passwords, colour
    /// and cache.
    fn prefs_advanced(&mut self, ui: &mut Ui) {
        let mut instance = false;
        let p = &mut self.prefs;
        gtk::section(ui, &tr("Window"), |ui| {
            instance = check_tip(ui, &mut p.single_instance, "Open files in the Comix window already open.", "Opening a file while Comix is running shows it in that window instead of starting another Comix.");
            #[cfg(windows)]
            check_tip(ui, &mut p.minimize_to_tray, "Minimize to the notification area.", "When Comix is minimized, its window is hidden and an icon stays in the notification area; a click on the icon shows it again.");
        });
        gtk::section(ui, &tr("Files"), |ui| {
            let mut buf = p.temp_dir.clone();
            gtk::split_row(ui, 240.0, |ui| { let _ = gtk::label(ui, &format!("{}:", tr("Folder for temporary files"))); }, |ui| {
                let r = gtk::entry(ui, "tempdir", &mut buf, 240.0);
                r.on_hover_text(tr("Where pages of RAR archives and pages given to other programs are written for a while. Empty: the folder of the system."));
            });
            if buf != p.temp_dir {
                p.temp_dir = buf;
                crate::prefs::set_temp_dir(&p.temp_dir);
            }
            let saved = crate::secrets::count();
            if gtk::button(ui, None, &fmt1("Forget the saved passwords (%d)", &saved), saved > 0).clicked() {
                crate::secrets::forget_all();
            }
        });
        gtk::section(ui, &tr("Cache"), |ui| {
            check_tip(ui, &mut p.cache, "Use a cache to speed up browsing.", "Cache the images that are next to the currently viewed image in order to speed up browsing. Since the speed improvements are quite big, it is recommended that you have this preference set, unless you are running short on free RAM.");
        });
        let mut reread = false;
        gtk::section(ui, &tr("Colour"), |ui| {
            reread = check_tip(ui, &mut p.color_management, "Use the colour profiles of the images.", "Convert pages that carry a colour profile (ICC), and CMYK scans made for printing, to the colours of the screen.");
        });
        if reread {
            imageops::set_color_management(self.prefs.color_management);
            self.reload_pages();
        }
        if instance {
            let ctx = ui.ctx().clone();
            self.update_single_instance(&ctx);
        }
    }

    fn prefs_display(&mut self, ui: &mut Ui) {
        let mut redraw = false;
        gtk::section(ui, &tr("Default modes"), |ui| {
            gtk::check(ui, &mut self.prefs.default_double_page, &tr("Use double page mode by default."), true);
            gtk::check(ui, &mut self.prefs.default_fullscreen, &tr("Use fullscreen by default."), true);
            gtk::check(ui, &mut self.prefs.default_manga_mode, &tr("Use manga mode by default."), true);
            gtk::check(ui, &mut self.prefs.default_continuous, &tr("Use continuous mode by default."), true);
            let mut v = self.prefs.continuous_gap as f64;
            if spin_row(ui, "Space between pages in continuous mode (in pixels)", "", &mut v, 0.0, 200.0, 1.0, 0, 80.0) {
                self.prefs.continuous_gap = v as u32;
            }
            let items = [tr("Best fit mode"), tr("Fit width mode"), tr("Fit height mode"), tr("Manual zoom mode"), tr("Fit to size mode")];
            let mut s = self.prefs.default_zoom_mode as usize;
            gtk::split_row(ui, 200.0, |ui| { let _ = gtk::label(ui, &format!("{}:", tr("Default zoom mode"))); }, |ui| { let _ = gtk::combo(ui, "zoom", &mut s, &items, 200.0); });
            self.prefs.default_zoom_mode = s as u8;
        });
        gtk::section(ui, &tr("Fullscreen"), |ui| {
            redraw |= gtk::check(ui, &mut self.prefs.hide_all_in_fullscreen, &tr("Automatically hide all toolbars in fullscreen."), true).changed();
        });
        gtk::section(ui, &tr("Slideshow"), |ui| {
            let mut v = self.prefs.slideshow_delay as f64 / 1000.0;
            if spin_row(ui, "Slideshow delay (in seconds)", "", &mut v, 0.5, 3600.0, 0.1, 1, 200.0) {
                self.prefs.slideshow_delay = (v * 1000.0).round() as u32;
            }
        });
        gtk::section(ui, &tr("Comments"), |ui| {
            let mut buf = self.dialogs.ext_buf.take().unwrap_or_else(|| self.prefs.comment_extensions.join(", "));
            let mut done = false;
            gtk::split_row(
                ui,
                200.0,
                |ui| { let _ = gtk::label(ui, &format!("{}:", tr("Comment extensions"))); },
                |ui| {
                    let r = gtk::entry(ui, "ext", &mut buf, 200.0);
                    done = r.lost_focus();
                    r.on_hover_text(tr("Treat all files found within archives, that have one of these file endings, as comments."));
                },
            );
            self.dialogs.ext_buf = Some(buf);
            if done {
                self.commit_extensions();
            }
        });
        gtk::section(ui, &tr("Rotation"), |ui| {
            redraw |= check_tip(ui, &mut self.prefs.auto_rotate_from_exif, "Automatically rotate images according to their metadata.", "Automatically rotate images when an orientation is specified in the image metadata, such as in an Exif tag.");
            let items = [tr("Never"), tr("Wide pages 90 degrees CW"), tr("Wide pages 90 degrees CCW"), tr("Tall pages 90 degrees CW"), tr("Tall pages 90 degrees CCW")];
            let mut s = self.prefs.auto_rotate_depending_on_size as usize;
            gtk::split_row(ui, 220.0, |ui| { let _ = gtk::label(ui, &format!("{}:", tr("Rotate by page size"))); }, |ui| {
                if gtk::combo(ui, "autorot", &mut s, &items, 220.0) {
                    self.prefs.auto_rotate_depending_on_size = s as u8;
                    redraw = true;
                }
            });
        });
        gtk::section(ui, &tr("Language"), |ui| {
            let mut items = vec![tr("Automatic")];
            items.extend(i18n::LANGUAGES.iter().map(|l| l.1.to_string()));
            let mut s = i18n::LANGUAGES.iter().position(|l| l.0 == self.prefs.language).map(|i| i + 1).unwrap_or(0);
            gtk::split_row(ui, 200.0, |ui| { let _ = gtk::label(ui, &format!("{}:", tr("Language"))); }, |ui| {
                if gtk::combo(ui, "lang", &mut s, &items, 200.0) {
                    self.prefs.language = if s == 0 { "auto".into() } else { i18n::LANGUAGES[s - 1].0.into() };
                }
            });
            gtk::wrapped_label(ui, &tr("Restart Comix to apply the language change."), gtk::font_italic(), 440.0);
        });
        if redraw {
            self.draw_image(false, false);
        }
    }

    // ------------------------------------------------------------------
    fn dlg_properties(&mut self, ctx: &Context) {
        let Some((mut tab, mut pages)) = self.dialogs.props.take() else { return };
        let tabs: Vec<String> = pages.iter().map(|p| p.tab.clone()).collect();
        let mut close = false;
        // Tall enough for the longest page (ComicInfo can have many rows).
        let rows = pages.iter().map(|p| p.secondary.len() + if p.wrap.is_empty() { 0 } else { 4 }).max().unwrap_or(0);
        let h = (148.0 + 23.0 * rows as f32 + 110.0 + (gtk::font_size() - 13.0) * 8.0 + gtk::look().shadow).max(390.0);
        close |= window(ctx, "props", &tr("Properties"), vec2(620.0, h), false, |ui| {
            let mut c = false;
            with_actions(
                ui,
                |ui| {
                    gtk::notebook(ui, "props", &tabs, &mut tab, |ui, t| {
                        let pg = &mut pages[t];
                        let r = ui.max_rect().shrink(12.0);
                        if pg.thumb.is_none() {
                            pg.thumb = Some(upload(ui.ctx(), &format!("prop-{t}"), &pg.thumb_img));
                        }
                        let mut tw = 0.0;
                        if let Some(tx) = &pg.thumb {
                            let sz = tx.resolution_vec2();
                            tw = sz.x + 12.0;
                            ui.painter().image(tx.id(), Rect::from_min_size(r.min, sz), UV, Color32::WHITE);
                        }
                        let cx = ui.ctx().clone();
                        // Tall enough for its lines in the font of the theme.
                        let lh = gtk::font_size() * 1.25 + 5.0;
                        let need = 22.0 + lh + 6.0 + pg.main.len() as f32 * lh + gtk::look().shadow + 4.0;
                        let ir = Rect::from_min_max(pos2(r.left() + tw, r.top()), pos2(r.right(), r.top() + need.max(130.0)));
                        gtk::info_box(&mut ui.new_child(egui::UiBuilder::new().max_rect(ir)), ir.size(), |ui| {
                            gtk::bold_label(ui, &gtk::ellipsize_middle(&cx, &pg.name, &gtk::font_bold(), ir.width() - 24.0));
                            ui.add_space(6.0);
                            for m in &pg.main {
                                gtk::label(ui, m);
                            }
                        });
                        let lw = pg.secondary.iter().map(|s| gtk::text_width(ui, &format!("{}:", s.0), gtk::font_bold())).fold(0.0, f32::max);
                        let mut y = ir.bottom() + 18.0;
                        for (d, v) in &pg.secondary {
                            let pa = ui.painter();
                            pa.text(pos2(r.left() + lw, y), Align2::RIGHT_TOP, format!("{d}:"), gtk::font_bold(), fg());
                            let v = gtk::ellipsize_middle(&cx, v, &gtk::font(), r.width() - lw - 10.0);
                            pa.text(pos2(r.left() + lw + 10.0, y), Align2::LEFT_TOP, v, gtk::font(), fg());
                            y += 23.0;
                        }
                        if !pg.wrap.is_empty() {
                            let g = cx.fonts_mut(|f| f.layout(pg.wrap.clone(), gtk::font(), fg(), r.width()));
                            let clip = ui.painter().with_clip_rect(Rect::from_min_max(pos2(r.left(), y + 4.0), r.max));
                            clip.galley(pos2(r.left(), y + 4.0), g, fg());
                        }
                    })
                },
                |_| {},
                |ui| c = gtk::button(ui, self.icons.get("stop"), &trm("_Close"), true).clicked(),
            );
            close |= c;
        });
        if !close {
            self.dialogs.props = Some((tab, pages));
        }
    }

    // ------------------------------------------------------------------
    fn dlg_comments(&mut self, ctx: &Context) {
        let Some((mut tab, pages)) = self.dialogs.comments.take() else { return };
        let tabs: Vec<String> = pages.iter().map(|p| p.0.clone()).collect();
        let mut close = false;
        close |= window(ctx, "comments", &tr("Comments"), vec2(600.0, 550.0), true, |ui| {
            let mut c = false;
            with_actions(
                ui,
                |ui| {
                    gtk::notebook(ui, "comments", &tabs, &mut tab, |ui, t| {
                        let r = ui.max_rect().shrink(8.0);
                        let g = ui.painter().layout(pages[t].1.clone(), gtk::font_mono(), gtk::text_col(), r.width() - gtk::SCROLLBAR_W - 14.0);
                        let h = g.size().y + 16.0;
                        scrolled(ui, Id::unique(("comment", t)), r, gtk::base(), h, 45.0, |ui, cr| {
                            // Selectable, so text can be copied.
                            let l = egui::Label::new(g).selectable(true);
                            ui.put(Rect::from_min_size(cr.min + vec2(6.0, 6.0), vec2(cr.width() - 12.0, h - 16.0)), |ui: &mut Ui| {
                                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| ui.add(l)).inner
                            });
                        });
                    })
                },
                |_| {},
                |ui| c = gtk::button(ui, self.icons.get("stop"), &trm("_Close"), true).clicked(),
            );
            close |= c;
        });
        if !close {
            self.dialogs.comments = Some((tab, pages));
        }
    }

    // ------------------------------------------------------------------
    fn dlg_enhance(&mut self, ctx: &Context) {
        if !self.dialogs.enhance_open {
            return;
        }
        if self.dialogs.histogram_dirty {
            self.dialogs.histogram_dirty = false;
            self.dialogs.hist_tex = self.left_image.as_ref().map(|i| upload(ctx, "histogram", &imageops::draw_histogram(i, 170, 170, false)));
        }
        let mut e = self.enhancer;
        let mut apply = false;
        let mut close = false;
        close |= window(ctx, "enhance", &tr("Enhance image"), vec2(360.0, 450.0), false, |ui| {
            let (mut c, mut defaults) = (false, false);
            with_actions(
                ui,
                |ui| {
                    let r = ui.max_rect();
                    let hr = Rect::from_center_size(pos2(r.center().x, r.top() + 88.0), vec2(262.0, 170.0));
                    if let Some(t) = &self.dialogs.hist_tex {
                        ui.painter().image(t.id(), hr, UV, Color32::WHITE);
                    }
                    ui.add_space(180.0);
                    gtk::hsep(ui.painter(), r.left(), r.right(), ui.cursor().top());
                    ui.add_space(8.0);
                    let labels = [tr("Brightness"), tr("Contrast"), tr("Saturation"), tr("Sharpness")];
                    let lw = labels.iter().map(|l| gtk::text_width(ui, l, gtk::font())).fold(0.0, f32::max) + 8.0;
                    for (i, l) in labels.iter().enumerate() {
                        let v = match i {
                            0 => &mut e.brightness,
                            1 => &mut e.contrast,
                            2 => &mut e.saturation,
                            _ => &mut e.sharpness,
                        };
                        let on = i != 1 || !e.autocontrast;
                        ui.horizontal(|ui| {
                            let (lr, _) = ui.allocate_exact_size(vec2(lw, 24.0), Sense::hover());
                            gtk::text(ui.painter(), lr.right_center(), Align2::RIGHT_CENTER, &format!("{l}:"), gtk::font(), fg(), on);
                            let mut d = (*v as f64) - 1.0;
                            let w = r.width() - lw - 12.0;
                            let (ch, end) = gtk::hscale(ui, &format!("enh{i}"), &mut d, -1.0, 1.0, w, Some(2), on);
                            if ch {
                                *v = (d + 1.0) as f32;
                            }
                            apply |= end;
                        });
                    }
                    ui.add_space(4.0);
                    gtk::hsep(ui.painter(), r.left(), r.right(), ui.cursor().top());
                    ui.add_space(8.0);
                    apply |= check_tip(ui, &mut e.autocontrast, "Automatically adjust contrast.", "Automatically adjust contrast (both lightness and darkness), separately for each colour band.");
                    apply |= check_tip(ui, &mut e.invert, "Invert colours.", "Show the negative of the image (useful to read white text on black at night).");
                },
                |_| {},
                |ui| {
                    c = gtk::button(ui, None, &tr("OK"), true).clicked();
                    defaults = gtk::button(ui, None, &tr("Defaults"), true).clicked();
                },
            );
            if defaults {
                e = Default::default();
                apply = true;
            }
            close |= c;
        });
        self.enhancer = e;
        if apply {
            self.draw_image(false, false);
        }
        self.dialogs.enhance_open = !close;
    }

    // ------------------------------------------------------------------
    // Archive editor
    // ------------------------------------------------------------------
    fn start_edit(&mut self) -> EditState {
        let (tx, rx) = crossbeam_channel::unbounded();
        let src = self.fh.source();
        std::thread::spawn(move || {
            let to_src = |e: &Entry| -> Option<ImageSource> {
                Some(match e {
                    Entry::Disk(p) => ImageSource::Disk(p.clone()),
                    Entry::InArchive(n) => ImageSource::Memory { name: n.clone(), data: src.bytes(e)? },
                })
            };
            for e in &src.entries {
                let msg = match to_src(e) {
                    Some(s) => {
                        let t = edit_thumb(&s);
                        Loaded::Image(s, t)
                    }
                    None => Loaded::Failed,
                };
                if tx.send(msg).is_err() {
                    return;
                }
            }
            for e in &src.comments {
                let _ = tx.send(to_src(e).map(Loaded::Other).unwrap_or(Loaded::Failed));
            }
            let _ = tx.send(Loaded::Done);
        });
        EditState { tab: 0, images: vec![], others: vec![], sel: BTreeSet::new(), sel_other: None, rx, loading: true, failed: 0, drag: None, menu: None, saving: None }
    }

    fn dlg_edit(&mut self, ctx: &Context) {
        if std::mem::take(&mut self.dialogs.start_edit) && self.dialogs.edit.is_none() {
            self.dialogs.edit = Some(self.start_edit());
        }
        let Some(mut st) = self.dialogs.edit.take() else { return };
        while let Ok(l) = st.rx.try_recv() {
            match l {
                Loaded::Image(src, ci) => st.images.push(EditImg { src, tex: ctx.load_texture("edit", ci, TextureOptions::LINEAR) }),
                Loaded::Other(s) => st.others.push(s),
                Loaded::Failed => st.failed += 1,
                Loaded::Done => st.loading = false,
            }
        }
        if let Some(rx) = &st.saving {
            match rx.try_recv() {
                Ok(Ok(())) => return, // Saved: close the dialog.
                Ok(Err(e)) => {
                    st.saving = None;
                    eprintln!("! {e}");
                    self.dialogs.msg = Some(Msg {
                        icon: "dialog-error",
                        primary: tr("The new archive could not be saved!"),
                        secondary: format!("{}\n{}", tr("The original files have not been removed."), e),
                        buttons: Buttons::Close,
                        entry: None,
                        secret: false,
                        check: None,
                        action: MainMsg::Info,
                    });
                }
                Err(_) => {}
            }
        }
        let busy = st.loading || st.saving.is_some();
        if busy {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        let tabs = [tr("Images"), tr("Other files")];
        let (mut save, mut import, mut close) = (false, false, false);
        let mut tab = st.tab;
        let blocked = self.dialogs.msg.is_some();
        close |= window(ctx, "edit", &tr("Edit archive"), vec2(750.0, 600.0), true, |ui| {
            if busy || blocked {
                ui.disable();
            }
            let mut c = false;
            let (failed, has_images) = (st.failed, !st.images.is_empty());
            with_actions(
                ui,
                |ui| {
                    gtk::notebook(ui, "edit", &tabs, &mut tab, |ui, t| if t == 0 { edit_images(ui, &mut st, &self.icons) } else { edit_others(ui, &mut st, &self.icons) });
                },
                |ui| {
                    import = gtk::button(ui, self.icons.get("add"), &tr("Import"), !busy).clicked();
                    if failed > 0 {
                        gtk::label(ui, &fmt1("%d files could not be read and will be left out.", &failed));
                    }
                },
                |ui| {
                    save = gtk::button(ui, self.icons.get("save-as"), &tr("Save As"), !busy && has_images).clicked();
                    c = gtk::button(ui, self.icons.get("stop"), &tr("Cancel"), true).clicked();
                },
            );
            close |= c;
        });
        st.tab = tab;
        if import {
            for p in rfd::FileDialog::new().set_title(tr("Open")).pick_files().unwrap_or_default() {
                let s = ImageSource::Disk(p.clone());
                if crate::filehandler::is_image_file(&p) {
                    let t = edit_thumb(&s);
                    st.images.push(EditImg { src: s, tex: ctx.load_texture("edit", t, TextureOptions::LINEAR) });
                } else {
                    st.others.push(s);
                }
            }
        }
        if save {
            let base = self.fh.get_path_to_base().unwrap_or_default();
            let stem = if self.fh.archive_type.is_some() { base.file_stem() } else { base.file_name() };
            let name = format!("{}.cbz", stem.unwrap_or_default().to_string_lossy());
            let mut d = rfd::FileDialog::new().set_title(tr("Archives are stored as ZIP files.")).set_file_name(name).add_filter("ZIP", &["cbz", "zip"]);
            if let Some(dir) = base.parent() {
                d = d.set_directory(dir);
            }
            if let Some(out) = d.save_file() {
                let (tx, rx) = crossbeam_channel::bounded(1);
                let imgs: Vec<_> = st.images.iter().map(|i| i.src.clone()).collect();
                let others = st.others.clone();
                std::thread::spawn(move || drop(tx.send(save_archive(&imgs, &others, &out))));
                st.saving = Some(rx);
            }
        }
        if !close || st.saving.is_some() {
            self.dialogs.edit = Some(st);
        }
    }

    // ------------------------------------------------------------------
    fn dlg_bookmarks(&mut self, ctx: &Context) {
        if std::mem::take(&mut self.dialogs.bm_start) && self.dialogs.bm.is_none() {
            // Newest first, like the menu.
            self.dialogs.bm = Some((self.bookmarks.bookmarks.iter().rev().cloned().collect(), None));
        }
        let Some((mut list, mut sel)) = self.dialogs.bm.take() else { return };
        let mut close = false;
        close |= window(ctx, "bookmarks", &tr("Edit bookmarks"), vec2(520.0, 450.0), true, |ui| {
            // Delete removes the bookmark, unless it is typed in the note.
            let typing = ui.memory(|m| m.focused().is_some());
            let (mut c, mut del) = (false, !typing && ui.input(|i| i.key_pressed(Key::Delete)));
            let mut mv = 0i32;
            let valid = sel.is_some();
            let can_up = sel.is_some_and(|s| s > 0);
            let can_down = sel.is_some_and(|s| s + 1 < list.len());
            with_actions(
                ui,
                |ui| {
                    let r = ui.max_rect();
                    let pw = 80.0;
                    let head = Rect::from_min_size(r.min, vec2(r.width(), 24.0));
                    gtk::button_bg(ui.painter(), head, gtk::BtnState { sensitive: true, ..Default::default() }, 0.0);
                    ui.painter().text(head.left_center() + vec2(30.0, 0.0), Align2::LEFT_CENTER, tr("Name"), gtk::font(), fg());
                    ui.painter().text(pos2(head.right() - pw - 15.0, head.center().y), Align2::LEFT_CENTER, tr("Page"), gtk::font(), fg());
                    let body = Rect::from_min_max(pos2(r.left(), head.bottom()), pos2(r.right(), r.bottom() - 34.0));
                    // The note of the selected bookmark, below the list.
                    let nr = Rect::from_min_max(pos2(r.left(), r.bottom() - 26.0), r.max);
                    let mut nui = ui.new_child(egui::UiBuilder::new().max_rect(nr).layout(egui::Layout::left_to_right(egui::Align::Center)));
                    let nl = format!("{}:", tr("Note"));
                    let lw = gtk::text_width(&nui, &nl, gtk::font()) + 8.0;
                    let _ = gtk::label(&mut nui, &nl);
                    match sel.and_then(|s| list.get_mut(s)) {
                        Some(b) => {
                            let _ = gtk::entry(&mut nui, "bm-note", &mut b.note, nr.width() - lw - 4.0);
                        }
                        None => {
                            nui.disable();
                            let _ = gtk::entry(&mut nui, "bm-note-off", &mut String::new(), nr.width() - lw - 4.0);
                        }
                    }
                    let rh = 24.0;
                    scrolled(ui, Id::unique("bm-list"), body, gtk::base(), list.len() as f32 * rh, 48.0, |ui, cr| {
                        for (i, b) in list.iter().enumerate() {
                            let row = Rect::from_min_size(cr.min + vec2(0.0, i as f32 * rh), vec2(cr.width(), rh));
                            if ui.interact(row, Id::unique(("bm", i)), Sense::click()).clicked() {
                                sel = Some(i);
                            }
                            let on = sel == Some(i);
                            list_row_bg(ui, row, i, on);
                            let fg = if on { gtk::sel_fg() } else { fg() };
                            let ic = if b.archive_type.is_some() { "comix-archive" } else { "comix-image" };
                            if let Some(t) = self.icons.get(ic) {
                                ui.painter().image(t.id(), Rect::from_min_size(row.min + vec2(6.0, 4.0), vec2(16.0, 16.0)), UV, Color32::WHITE);
                            }
                            let n = gtk::ellipsize_middle(&ui.ctx().clone(), &b.name, &gtk::font(), row.width() - pw - 40.0);
                            ui.painter().text(row.left_center() + vec2(30.0, 0.0), Align2::LEFT_CENTER, n, gtk::font(), fg);
                            ui.painter().text(pos2(row.right() - pw, row.center().y), Align2::LEFT_CENTER, format!("{} / {}", b.page, b.numpages), gtk::font(), fg);
                        }
                    });
                },
                |ui| {
                    if gtk::button(ui, None, &tr("Move up"), can_up).clicked() {
                        mv = -1;
                    }
                    if gtk::button(ui, None, &tr("Move down"), can_down).clicked() {
                        mv = 1;
                    }
                },
                |ui| {
                    c = gtk::button(ui, self.icons.get("stop"), &trm("_Close"), true).clicked();
                    del |= gtk::button(ui, self.icons.get("remove"), &tr("Remove"), valid).clicked();
                },
            );
            if let Some(s) = sel {
                if del {
                    list.remove(s);
                    sel = if list.is_empty() { None } else { Some(s.min(list.len() - 1)) };
                } else if mv != 0 {
                    let t = (s as i32 + mv).clamp(0, list.len() as i32 - 1) as usize;
                    list.swap(s, t);
                    sel = Some(t);
                }
            }
            close |= c;
        });
        if close {
            self.bookmarks.bookmarks = list.into_iter().rev().collect();
            self.bookmarks.save();
        } else {
            self.dialogs.bm = Some((list, sel));
        }
    }

    // ------------------------------------------------------------------
    /// "Go to page" (MComix #99): a page number with a preview of it.
    fn dlg_goto(&mut self, ctx: &Context) {
        let Some((mut page, mut thumb)) = self.dialogs.goto.take() else { return };
        let n = self.fh.get_number_of_pages().max(1);
        if !self.fh.file_loaded {
            return;
        }
        let want = (page.round() as usize).clamp(1, n);
        if thumb.as_ref().map(|t| t.0) != Some(want) {
            let img = imageops::add_border(&imageops::make_thumbnail(&self.fh.get_page(want), 220, 300, 0), 1, [0, 0, 0, 255]);
            thumb = Some((want, upload(ctx, "goto-thumb", &img)));
        }
        let (mut go, mut close) = (false, false);
        close |= window(ctx, "goto", &tr("Go to page"), vec2(300.0, 430.0), false, |ui| {
            let mut c = false;
            with_actions(
                ui,
                |ui| {
                    let r = ui.max_rect();
                    if let Some((_, t)) = &thumb {
                        let sz = t.resolution_vec2();
                        let tr_ = Rect::from_min_size(pos2(r.center().x - sz.x / 2.0, r.top() + 4.0 + (302.0 - sz.y) / 2.0), sz);
                        ui.painter().image(t.id(), tr_, UV, Color32::WHITE);
                    }
                    let row = Rect::from_min_size(pos2(r.left(), r.top() + 318.0), vec2(r.width(), 26.0));
                    let mut rui = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
                    let _ = gtk::label(&mut rui, &format!("{}:", tr("Page")));
                    if gtk::spin(&mut rui, "goto-page", &mut page, 1.0, n as f64, 1.0, 0, 80.0) {
                        page = page.clamp(1.0, n as f64);
                    }
                    rui.add_space(22.0);
                    let _ = gtk::label(&mut rui, &fmt1("of %d", &n));
                    // The slider moves through the book quickly.
                    let sr = Rect::from_min_size(pos2(r.left(), row.bottom() + 6.0), vec2(r.width(), 20.0));
                    let mut sui = ui.new_child(egui::UiBuilder::new().max_rect(sr));
                    let mut v = page;
                    if gtk::hscale(&mut sui, "goto-scale", &mut v, 1.0, n as f64, sr.width(), None, true).0 {
                        page = v.round();
                    }
                },
                |_| {},
                |ui| {
                    go = gtk::button(ui, self.icons.get("jump"), &tr("Go"), true).clicked();
                    c = gtk::button(ui, self.icons.get("stop"), &tr("Cancel"), true).clicked();
                },
            );
            if ui.input(|i| i.key_pressed(Key::Enter)) {
                go = true;
            }
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                c = true;
            }
            close |= c;
        });
        if go {
            self.set_page((page.round() as usize).clamp(1, n));
        } else if !close {
            self.dialogs.goto = Some((page, thumb));
        }
    }

    // ------------------------------------------------------------------
    fn dlg_about(&mut self, ctx: &Context) {
        let Some(mut tab) = self.dialogs.about else { return };
        if self.dialogs.logo.is_none() {
            let px = (200.0 * ctx.pixels_per_point()) as u32;
            self.dialogs.logo = crate::icons::render_logo_svg(px).map(|i| ctx.load_texture("logo", i, TextureOptions::LINEAR));
        }
        let tabs = [tr("About"), tr("Credits")];
        let mut close = false;
        close |= window(ctx, "about", &tr("About"), vec2(620.0, 560.0), false, |ui| {
            let mut c = false;
            with_actions(
                ui,
                |ui| {
                    gtk::notebook(ui, "about", &tabs, &mut tab, |ui, t| if t == 0 { self.about_page(ui) } else { credits_page(ui) });
                },
                |_| {},
                |ui| c = gtk::button(ui, self.icons.get("stop"), &trm("_Close"), true).clicked(),
            );
            close |= c;
        });
        self.dialogs.about = (!close).then_some(tab);
    }

    fn about_page(&self, ui: &mut Ui) {
        let r = ui.max_rect();
        if let Some(t) = &self.dialogs.logo {
            ui.painter().image(t.id(), Rect::from_center_size(pos2(r.center().x, r.top() + 112.0), vec2(200.0, 200.0)), UV, Color32::WHITE);
        }
        // "Com" + "ix" + version, in the original colours.
        let f = gtk::font_sized(27.0, true);
        let grey = Color32::from_rgb(0x33, 0x33, 0x33);
        let parts = [("Com", grey), ("ix", Color32::from_rgb(0x79, 0x94, 0x1b)), (concat!(" ", env!("CARGO_PKG_VERSION")), grey)];
        let total: f32 = parts.iter().map(|p| gtk::text_width(ui, p.0, f.clone())).sum();
        let mut x = r.center().x - total / 2.0;
        for (s, c) in parts {
            x = ui.painter().text(pos2(x, r.top() + 222.0), Align2::LEFT_TOP, s, f.clone(), c).right();
        }
        let mut y = r.top() + 272.0;
        let mut line = |s: &str, f: egui::FontId, gap: f32| {
            let mut job = egui::text::LayoutJob::simple(s.to_string(), f, fg(), r.width() - 24.0);
            job.halign = egui::Align::Center;
            let g = ui.painter().layout_job(job);
            ui.painter().galley(pos2(r.center().x, y), g.clone(), fg());
            y += g.size().y + gap;
        };
        line(&tr("Comix is an image viewer specifically designed to handle comic books."), gtk::font(), 4.0);
        line(&tr("It reads ZIP, RAR and tar archives, as well as plain image files."), gtk::font(), 14.0);
        line(&tr("Comix is licensed under the GNU General Public License."), gtk::font(), 14.0);
        line("Copyright © 2005-2009 Pontus Ekberg", gtk::font_small(), 3.0);
        line("Copyright © 2026 Sebastian Sotomontes", gtk::font_small(), 12.0);
        line("http://comix.sourceforge.net", gtk::font_small(), 0.0);
    }

    // ------------------------------------------------------------------
    fn dlg_maintenance(&mut self, ctx: &Context) {
        let Some(mut m) = self.dialogs.maint.take() else { return };
        let base = thumbnail::thumb_base();
        let mut close = false;
        let mut start = false;
        close |= window(ctx, "maint", &tr("Thumbnail maintenance"), vec2(560.0, 350.0), false, |ui| {
            let mut c = false;
            let running = m.run.is_some();
            with_actions(
                ui,
                |ui| {
                    let w = ui.max_rect().width();
                    gtk::styled_label(ui, &tr("Cleanup thumbnails"), gtk::font_sized(15.6, true), fg(), true);
                    ui.add_space(4.0);
                    let r = ui.max_rect();
                    gtk::hsep(ui.painter(), r.left(), r.right(), ui.cursor().top());
                    ui.add_space(8.0);
                    gtk::wrapped_label(ui, &tr("Thumbnails for files (such as image files and comic book archives) are stored in your home directory. Many different applications use and create these thumbnails, but sometimes thumbnails remain even though the original files have been removed - wasting space. This dialog can cleanup your stored thumbnails by removing orphaned and outdated thumbnails."), gtk::font_italic(), w);
                    ui.add_space(10.0);
                    let rows = [
                        (tr("Thumbnail directory"), base.display().to_string()),
                        (tr("Total number of thumbnails"), m.count.to_string()),
                        (tr("Total size of thumbnails"), format_mib(m.size)),
                    ];
                    bold_rows(ui, &rows);
                    ui.add_space(10.0);
                    gtk::wrapped_label(ui, &tr("Do you want to cleanup orphaned and outdated thumbnails now?"), gtk::font_italic(), w);
                },
                |_| {},
                |ui| {
                    start = gtk::button(ui, self.icons.get("clear"), &tr("Cleanup"), !running).clicked();
                    c = gtk::button(ui, self.icons.get("stop"), &trm("_Close"), !running).clicked();
                },
            );
            close |= c;
        });
        if start {
            let p = Arc::new(Mutex::new(CleanProgress::default()));
            let (p2, b2) = (p.clone(), base.clone());
            std::thread::spawn(move || thumbnail::cleanup(&b2, &p2));
            m.run = Some(p);
        }
        if let Some(run) = &m.run {
            let g = run.lock().unwrap().clone();
            let frac = if g.total > 0 { g.done as f32 / g.total as f32 } else { 0.0 };
            let rows = [(tr("Number of removed thumbnails"), g.removed.to_string()), (tr("Total size of removed thumbnails"), format_mib(g.bytes))];
            let last = if g.last.is_empty() { String::new() } else { fmt1("Removed thumbnail for '%s'", &g.last) };
            if progress_window(ctx, &self.icons, &tr("Removing thumbnails"), &rows, frac, &last) {
                run.lock().unwrap().cancel = true;
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
            if g.finished {
                (m.count, m.size) = thumbnail::count(&base);
                m.run = None;
            }
        }
        if !close || m.run.is_some() {
            self.dialogs.maint = Some(m);
        }
    }
}

/// "Adding books" / "Removing thumbnails" progress dialog. True = Stop.
pub fn progress_window(ctx: &Context, icons: &Icons, title: &str, rows: &[(String, String)], frac: f32, last: &str) -> bool {
    let mut stop = false;
    let closed = window(ctx, "progress", title, vec2(420.0, 140.0 + rows.len() as f32 * 18.0), false, |ui| {
        with_actions(
            ui,
            |ui| {
                bold_rows(ui, rows);
                ui.add_space(6.0);
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
                gtk::progress_bar(ui.painter(), r, frac);
                ui.add_space(4.0);
                let s = gtk::ellipsize_middle(&ui.ctx().clone(), last, &gtk::font_italic(), r.width());
                gtk::italic_label(ui, &s);
            },
            |_| {},
            |ui| stop = gtk::button(ui, icons.get("stop"), &tr("Stop"), true).clicked(),
        );
    });
    stop || closed
}

fn bold_rows(ui: &mut Ui, rows: &[(String, String)]) {
    let lw = rows.iter().map(|r| gtk::text_width(ui, &format!("{}:", r.0), gtk::font_bold())).fold(0.0, f32::max);
    for (d, v) in rows {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
        ui.painter().text(pos2(r.left() + lw, r.center().y), Align2::RIGHT_CENTER, format!("{d}:"), gtk::font_bold(), fg());
        let v = gtk::ellipsize_middle(&ui.ctx().clone(), v, &gtk::font(), r.width() - lw - 10.0);
        ui.painter().text(pos2(r.left() + lw + 10.0, r.center().y), Align2::LEFT_CENTER, v, gtk::font(), fg());
    }
}

/// Row background with GTK's "rules hint" stripes.
pub fn list_row_bg(ui: &Ui, row: Rect, i: usize, selected: bool) {
    if selected {
        gtk::row_selected_bg(ui.painter(), row);
    } else if i % 2 == 1 {
        gtk::fill(ui.painter(), row, bg());
    }
}

fn check_tip(ui: &mut Ui, v: &mut bool, label: &str, tip: &str) -> bool {
    let r = gtk::check(ui, v, &tr(label), true);
    let ch = r.changed();
    r.on_hover_text(tr(tip));
    ch
}

#[allow(clippy::too_many_arguments)]
fn spin_row(ui: &mut Ui, label: &str, tip: &str, v: &mut f64, min: f64, max: f64, step: f64, digits: usize, w: f32) -> bool {
    let mut ch = false;
    gtk::split_row(
        ui,
        w,
        |ui| {
            let r = gtk::label(ui, &format!("{}:", tr(label)));
            if !tip.is_empty() {
                r.on_hover_text(tr(tip));
            }
        },
        |ui| ch = gtk::spin(ui, label, v, min, max, step, digits, w),
    );
    ch
}

/// gtk.ColorButton with a colour picker popup.
fn color_button(ui: &mut Ui, c: &mut [u8; 3]) -> bool {
    color_button_id(ui, "bg", c)
}

/// A colour button with its own popup (several in one window).
fn color_button_id(ui: &mut Ui, salt: &str, c: &mut [u8; 3]) -> bool {
    let id = Id::unique(("color-button", salt));
    let (r, resp) = ui.allocate_exact_size(vec2(78.0, 27.0), Sense::click());
    let mut open = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    gtk::button_bg(ui.painter(), r, gtk::BtnState { hover: resp.hovered(), pressed: open, sensitive: true, ..Default::default() }, 3.0);
    let sw = r.shrink2(vec2(15.0, 7.0));
    ui.painter().rect_filled(sw, CornerRadius::ZERO, Color32::from_rgb(c[0], c[1], c[2]));
    gtk::shadow_in(ui.painter(), sw);
    if resp.clicked() {
        open = !open;
    }
    let mut changed = false;
    if open {
        let ctx = ui.ctx().clone();
        let a = egui::Area::new(id.with("area")).order(egui::Order::Foreground).pivot(Align2::RIGHT_TOP).fixed_pos(r.right_bottom()).show(&ctx, |ui| {
            egui::Frame::NONE.fill(bg()).stroke(egui::Stroke::new(1.0, shade(bg(), 0.55))).inner_margin(8.0).show(ui, |ui| {
                ui.spacing_mut().slider_width = 220.0;
                let mut col = Color32::from_rgb(c[0], c[1], c[2]);
                if egui::color_picker::color_picker_color32(ui, &mut col, egui::color_picker::Alpha::Opaque) {
                    *c = [col.r(), col.g(), col.b()];
                    changed = true;
                }
            });
        });
        if a.response.clicked_elsewhere() && !resp.clicked() {
            open = false;
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(id, open));
    changed
}

fn credits_page(ui: &mut Ui) {
    let people = [
        ("Sebastian Sotomontes", "Revival, Rust port and maintenance"),
        ("Pontus Ekberg", "Original author (2005-2009)"),
        ("Emfox Zhou", "Simplified Chinese translation"),
        ("Xie Yanbo", "Simplified Chinese translation"),
        ("Manuel Quiñones", "Spanish translation"),
        ("Marcelo Góes", "Brazilian Portuguese translation"),
        ("Christoph Wolk", "German translation and Nautilus thumbnailer"),
        ("Raimondo Giammanco", "Italian translation"),
        ("GhePeU", "Italian translation"),
        ("Arthur Nieuwland", "Dutch translation"),
        ("Achraf Cherti", "French translation"),
        ("Benoît H.", "French translation"),
        ("Kamil Leduchowski", "Polish translation"),
        ("Darek Jakoniuk", "Polish translation"),
        ("Paul Chatzidimitriou", "Greek translation"),
        ("Carles Escrig Royo", "Catalan translation"),
        ("Hsin-Lin Cheng", "Traditional Chinese translation"),
        ("Wayne Su", "Traditional Chinese translation"),
        ("Mamoru Tasaka", "Japanese translation"),
        ("Ernő Drabik", "Hungarian translation"),
        ("Artyom Smirnov", "Russian translation"),
        ("Adrian C.", "Croatian translation"),
        ("김민기", "Korean translation"),
        ("Maryam Sanaat", "Persian translation"),
        ("Andhika Padmawan", "Indonesian translation"),
        ("Jan Nekvasil", "Czech translation"),
        ("Victor Castillejo", "Icon design"),
    ];
    let r = ui.max_rect().shrink(5.0);
    let rh = 23.0;
    scrolled(ui, Id::unique("credits"), r, bg(), people.len() as f32 * rh + 10.0, 46.0, |ui, cr| {
        for (i, (n, d)) in people.iter().enumerate() {
            let y = cr.top() + 8.0 + i as f32 * rh;
            ui.painter().text(pos2(cr.left() + 185.0, y), Align2::RIGHT_TOP, format!("{n}:"), gtk::font_bold(), fg());
            ui.painter().text(pos2(cr.left() + 195.0, y), Align2::LEFT_TOP, tr(d), gtk::font(), fg());
        }
    });
}

// --------------------------------------------------------------------------
// Archive editor pages
// --------------------------------------------------------------------------

fn edit_thumb(s: &ImageSource) -> ColorImage {
    let d = s.read().and_then(|b| imageops::decode(&b)).unwrap_or_else(crate::filehandler::missing_image);
    let t = imageops::add_border(&imageops::make_thumbnail(&d, 67, 100, 0), 1, [0x55, 0x55, 0x55, 255]);
    ColorImage::from_rgba_unmultiplied([t.width() as usize, t.height() as usize], t.as_raw())
}

/// Write to a temporary file next to <out>, then move it into place, so a
/// failure never damages an existing archive.
pub fn save_archive(imgs: &[ImageSource], others: &[ImageSource], out: &Path) -> Result<(), String> {
    let name = out.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let tmp: PathBuf = out.with_file_name(format!("tmp.{}.{}", std::process::id(), name));
    let stem = out.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let r = archive::pack_zip(imgs, others, &tmp, &stem).and_then(|_| std::fs::rename(&tmp, out).map_err(|e| e.to_string()));
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

/// Update a multiple selection after a click.
pub fn click_select(ui: &Ui, sel: &mut BTreeSet<usize>, i: usize) {
    let m = ui.input(|i| i.modifiers);
    if m.command {
        if !sel.remove(&i) {
            sel.insert(i);
        }
    } else if m.shift && !sel.is_empty() {
        let a = *sel.iter().next().unwrap();
        *sel = (a.min(i)..=a.max(i)).collect();
    } else {
        *sel = BTreeSet::from([i]);
    }
}

fn remove_menu(ui: &Ui, st: &mut EditState, icons: &Icons) -> bool {
    let Some((pos, mut ps)) = st.menu.take() else { return false };
    let items = [Item::act(Act::Custom(0), tr("Remove from archive"), Some("remove"), "", true)];
    match menu::show_popup(ui.ctx(), Id::unique("edit-menu"), pos, &items, icons, &mut ps, None) {
        MenuResult::Act(_) => return true,
        MenuResult::Close => {}
        MenuResult::None => st.menu = Some((pos, ps)),
    }
    false
}

fn edit_images(ui: &mut Ui, st: &mut EditState, icons: &Icons) {
    let r = ui.max_rect();
    let cell = vec2(82.0, 114.0);
    let cols = (((r.width() - gtk::SCROLLBAR_W) / cell.x) as usize).max(1);
    let rows = st.images.len().div_ceil(cols);
    let mut drop_at = None;
    scrolled(ui, Id::unique("edit-images"), r, gtk::base(), rows as f32 * cell.y + 6.0, 60.0, |ui, cr| {
        let ptr = ui.ctx().pointer_hover_pos();
        for i in 0..st.images.len() {
            let c = Rect::from_min_size(cr.min + vec2((i % cols) as f32 * cell.x + 3.0, (i / cols) as f32 * cell.y + 3.0), cell);
            if !c.intersects(ui.clip_rect()) {
                continue;
            }
            let resp = ui.interact(c, Id::unique(("edit-img", i)), Sense::click_and_drag());
            if resp.clicked() {
                click_select(ui, &mut st.sel, i);
            }
            if resp.secondary_clicked() {
                if !st.sel.contains(&i) {
                    st.sel = BTreeSet::from([i]);
                }
                st.menu = Some((resp.interact_pointer_pos().unwrap_or(c.center()), PopupState::default()));
            }
            if resp.drag_started() {
                st.drag = Some(i);
                st.sel = BTreeSet::from([i]);
            }
            if st.sel.contains(&i) {
                gtk::selected_bg(ui.painter(), c.shrink(1.0), 2.0);
            }
            let sz = st.images[i].tex.resolution_vec2();
            ui.painter().image(st.images[i].tex.id(), Rect::from_center_size(c.center(), sz), UV, Color32::WHITE);
            if let (Some(_), Some(p)) = (st.drag, ptr) {
                if c.contains(p) {
                    let after = p.x > c.center().x;
                    let x = if after { c.right() } else { c.left() };
                    gtk::vline(ui.painter(), x, c.top() + 4.0, c.bottom() - 4.0, Color32::BLACK);
                    drop_at = Some(i + after as usize);
                }
            }
            resp.on_hover_text(st.images[i].src.display_name());
        }
    });
    if st.drag.is_some() && !ui.input(|i| i.pointer.any_down()) {
        let from = st.drag.take().unwrap();
        if let Some(mut to) = drop_at {
            let it = st.images.remove(from);
            if to > from {
                to -= 1;
            }
            st.images.insert(to, it);
            st.sel = BTreeSet::from([to]);
        }
    }
    let del = ui.is_enabled() && ui.input(|i| i.key_pressed(Key::Delete));
    if remove_menu(ui, st, icons) || del {
        for i in std::mem::take(&mut st.sel).into_iter().rev() {
            st.images.remove(i);
        }
    }
}

fn edit_others(ui: &mut Ui, st: &mut EditState, icons: &Icons) {
    let full = ui.max_rect();
    let note = ui.painter().layout(tr("Please note that the only files that are automatically added to this list are those files in archives that Comix recognizes as comments."), gtk::font(), fg(), full.width() - 20.0);
    let nh = note.size().y + 20.0;
    ui.painter().galley(pos2(full.left() + 10.0, full.bottom() - nh + 10.0), note, fg());
    let r = Rect::from_min_max(full.min, pos2(full.right(), full.bottom() - nh));
    let rh = 23.0;
    scrolled(ui, Id::unique("edit-others"), r, gtk::base(), st.others.len() as f32 * rh, 46.0, |ui, cr| {
        for i in 0..st.others.len() {
            let row = Rect::from_min_size(cr.min + vec2(0.0, i as f32 * rh), vec2(cr.width(), rh));
            let resp = ui.interact(row, Id::unique(("edit-oth", i)), Sense::click());
            if resp.clicked() || resp.secondary_clicked() {
                st.sel_other = Some(i);
            }
            if resp.secondary_clicked() {
                st.menu = Some((resp.interact_pointer_pos().unwrap_or(row.center()), PopupState::default()));
            }
            let on = st.sel_other == Some(i);
            list_row_bg(ui, row, i, on);
            let fg = if on { gtk::sel_fg() } else { fg() };
            ui.painter().text(row.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, st.others[i].display_name(), gtk::font(), fg);
            ui.painter().text(row.right_center() - vec2(8.0, 0.0), Align2::RIGHT_CENTER, format!("{:.1} KiB", st.others[i].size() as f64 / 1024.0), gtk::font(), fg);
        }
    });
    let del = ui.is_enabled() && ui.input(|i| i.key_pressed(Key::Delete));
    if remove_menu(ui, st, icons) || del {
        if let Some(i) = st.sel_other.take().filter(|i| *i < st.others.len()) {
            st.others.remove(i);
        }
    }
}

/// Bring a secondary window to the front.
pub fn focus_window(ctx: &Context, name: &str) {
    ctx.send_viewport_cmd_to(ViewportId::from_hash_of(("comix", name)), ViewportCommand::Focus);
}

impl App {
    /// The skin editor: every change is seen at once in all of Comix.
    fn dlg_skin(&mut self, ctx: &Context) {
        use crate::theme::{Fonts, Style};
        let Some((mut t, before)) = self.dialogs.skin.take() else { return };
        let (mut save, mut cancel) = (false, false);
        let icons = self.icons.clone();
        let named = !t.name.trim().is_empty();
        let closed = window(ctx, "skin", &tr("Skin editor"), vec2(860.0, 560.0), false, |ui| {
            with_actions(
                ui,
                |ui| {
                    let r = ui.max_rect();
                    let left = Rect::from_min_max(r.min, pos2(r.left() + 400.0, r.bottom()));
                    let right = Rect::from_min_max(pos2(left.right() + 24.0, r.top()), r.max);
                    let mut lu = ui.new_child(egui::UiBuilder::new().max_rect(left).layout(egui::Layout::top_down(egui::Align::Min)));
                    lu.set_clip_rect(left);
                    gtk::section(&mut lu, &tr("Skin"), |ui| {
                        gtk::split_row(ui, 230.0, |ui| { let _ = gtk::label(ui, &format!("{}:", tr("Name"))); }, |ui| { let _ = gtk::entry(ui, "skin-name", &mut t.name, 230.0); });
                        gtk::split_row(ui, 230.0, |ui| { let _ = gtk::label(ui, &format!("{}:", tr("Author"))); }, |ui| { let _ = gtk::entry(ui, "skin-author", &mut t.author, 230.0); });
                    });
                    gtk::section(&mut lu, &tr("Style"), |ui| {
                        let styles = [tr("GTK+ 2 (Clearlooks)"), tr("Flat"), tr("Comic book")];
                        let mut s = match t.look.style { Style::Gtk => 0, Style::Flat => 1, Style::Comic => 2 };
                        gtk::split_row(ui, 230.0, |ui| { let _ = gtk::label(ui, &format!("{}:", tr("Drawing"))); }, |ui| {
                            if gtk::combo(ui, "skin-style", &mut s, &styles, 230.0) {
                                t.look.style = [Style::Gtk, Style::Flat, Style::Comic][s];
                            }
                        });
                        let fonts = ["DejaVu Sans".to_string(), "Inter".to_string(), tr("Comic Neue and Bangers")];
                        let mut f = match t.fonts { Fonts::Dejavu => 0, Fonts::Inter => 1, Fonts::Comic => 2 };
                        gtk::split_row(ui, 230.0, |ui| { let _ = gtk::label(ui, &format!("{}:", tr("Typeface"))); }, |ui| {
                            if gtk::combo(ui, "skin-fonts", &mut f, &fonts, 230.0) {
                                t.fonts = [Fonts::Dejavu, Fonts::Inter, Fonts::Comic][f];
                            }
                        });
                        let sets = ["tango", "linea", "vineta"];
                        let set_names = ["Tango".to_string(), tr("Line"), tr("Comic book")];
                        let mut k = sets.iter().position(|x| *x == crate::icons::set_of(&t)).unwrap_or(0);
                        gtk::split_row(ui, 230.0, |ui| { let _ = gtk::label(ui, &format!("{}:", tr("Icons"))); }, |ui| {
                            if gtk::combo(ui, "skin-icons", &mut k, &set_names, 230.0) {
                                t.icons = sets[k].to_string();
                            }
                        });
                    });
                    gtk::section(&mut lu, &tr("Shape"), |ui| {
                        let rows: [(&str, f32, f32, usize); 5] = [("Corners", 0.0, 12.0, 0), ("Line width", 1.0, 4.0, 1), ("Relief", 0.0, 1.5, 2), ("Shadow", 0.0, 8.0, 3), ("Text size", 10.0, 20.0, 4)];
                        for (label, lo, hi, which) in rows {
                            let l = &mut t.look;
                            let v: &mut f32 = match which { 0 => &mut l.radius, 1 => &mut l.line, 2 => &mut l.depth, 3 => &mut l.shadow, _ => &mut l.font_size };
                            let mut d = *v as f64;
                            gtk::split_row(ui, 230.0, |ui| { let _ = gtk::label(ui, &format!("{}:", tr(label))); }, |ui| {
                                if gtk::hscale(ui, &format!("skin-{which}"), &mut d, lo as f64, hi as f64, 230.0, Some(1), true).0 {
                                    *v = d as f32;
                                }
                            });
                        }
                        let _ = gtk::check(ui, &mut t.look.halftone, &tr("Halftone dots"), true);
                    });
                    let mut ru = ui.new_child(egui::UiBuilder::new().max_rect(right).layout(egui::Layout::top_down(egui::Align::Min)));
                    ru.set_clip_rect(right);
                    gtk::section(&mut ru, &tr("Colours"), |ui| {
                        let l = &mut t.look;
                        let mut cols: [(&str, &mut Color32); 13] = [
                            ("Window background", &mut l.bg),
                            ("Text", &mut l.fg),
                            ("Fields", &mut l.base),
                            ("Text in fields", &mut l.text),
                            ("Selection", &mut l.sel_bg),
                            ("Text in selection", &mut l.sel_fg),
                            ("Lines", &mut l.ink),
                            ("Accent", &mut l.accent),
                            ("Text on accent", &mut l.accent_fg),
                            ("Information box", &mut l.info_bg),
                            ("Border of the box", &mut l.info_border),
                            ("Tooltips", &mut l.tooltip_bg),
                            ("Behind the pages", &mut l.viewer_bg),
                        ];
                        for (i, (label, col)) in cols.iter_mut().enumerate() {
                            let mut rgb = [col.r(), col.g(), col.b()];
                            gtk::split_row(ui, 80.0, |ui| { let _ = gtk::label(ui, &format!("{}:", tr(label))); }, |ui| {
                                if color_button_id(ui, &format!("skin-col-{i}"), &mut rgb) {
                                    **col = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                                }
                            });
                        }
                    });
                },
                |_| {},
                |ui| {
                    save = gtk::button(ui, icons.get("save-as"), &tr("Save skin"), named).clicked();
                    cancel = gtk::button(ui, icons.get("stop"), &tr("Cancel"), true).clicked();
                },
            );
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                cancel = true;
            }
        });
        t.look.sanitize();
        // Seen at once everywhere.
        let shown = crate::theme::current();
        if t.look != shown.look || t.fonts != shown.fonts || t.icons != shown.icons {
            crate::theme::apply(ctx, &t);
            self.draw_image(false, false);
        }
        if save {
            match crate::theme::save_skin(&t, &crate::theme::skins_dir()).ok().and_then(|p| crate::theme::load_skin(&p)) {
                Some(saved) => {
                    self.prefs.theme = saved.id.clone();
                    let v = saved.look.viewer_bg;
                    self.prefs.bg_colour = (v.r() as u16 * 257, v.g() as u16 * 257, v.b() as u16 * 257);
                    crate::theme::apply(ctx, &saved);
                    self.draw_image(false, false);
                }
                None => {
                    self.set_message(fmt1("Could not save %s", &t.name));
                    self.dialogs.skin = Some((t, before));
                }
            }
        } else if cancel || closed {
            crate::theme::apply(ctx, &before);
            self.draw_image(false, false);
        } else {
            self.dialogs.skin = Some((t, before));
        }
    }
}