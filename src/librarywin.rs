//! librarywin.rs - The comic book library window (port of library.py).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use egui::{pos2, vec2, Align2, Color32, ColorImage, Context, Id, Key, Pos2, Rect, Sense, TextureHandle, TextureOptions, Ui, ViewportBuilder, ViewportId};

use crate::app::{fmt1, format_mib, App, STATUSBAR_H};
use crate::archive::{self, ArchiveType};
use crate::dialogs::{click_select, focus_window, list_row_bg, progress_window, scrolled, show_message, window, with_actions, Buttons, Msg, UV};
use crate::gtk::{self, shade, bg, fg};
use crate::i18n::{pyfmt, tr};
use crate::icons::Icons;
use crate::imageops;
use crate::library::{cover_dir, LibraryBackend, COLLECTION_ALL};
use crate::menu::{self, Act, Item, MenuResult, PopupState};
use crate::prefs::Prefs;

enum LibMsg {
    AddCollection,
    Rename(i64),
    RemoveCollection(i64),
    RemoveBooks(Vec<i64>),
}

#[derive(Clone)]
enum Drag {
    Books(Vec<i64>),
    Collection(i64),
}

#[derive(Default, Clone)]
struct AddProgress {
    done: usize,
    total: usize,
    added: usize,
    current: String,
    finished: bool,
    cancel: bool,
}

struct Row {
    id: i64,
    name: String,
    depth: usize,
    children: bool,
}

struct Info {
    name: String,
    lines: Vec<String>,
}

/// Set when the viewer put a book in the "Recent" collection.
static RECENT_CHANGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Put the archive <path> first in the "Recent" collection, in a thread
/// (adding a new book reads the archive and makes its cover).
pub fn add_to_recent_collection(path: PathBuf) {
    let _ = std::thread::Builder::new().name("comix-recent".into()).spawn(move || {
        if let Ok(b) = LibraryBackend::open() {
            if b.add_to_recent(&path) {
                RECENT_CHANGED.store(true, Ordering::SeqCst);
            }
        }
    });
}

const M_OPEN: u32 = 1;
const M_REMOVE_FROM_COLL: u32 = 2;
const M_REMOVE_BOOKS: u32 = 3;
const M_RENAME: u32 = 4;
const M_DUPLICATE: u32 = 5;
const M_REMOVE_COLL: u32 = 6;

pub struct LibraryWindow {
    pub focus: bool,
    pub hovered_drop: bool,
    backend: LibraryBackend,
    collection: i64,
    expanded: HashSet<i64>,
    rows: Vec<Row>,
    books: Vec<i64>,
    covers: HashMap<i64, TextureHandle>,
    rx: Option<crossbeam_channel::Receiver<(u64, i64, ColorImage)>>,
    token: Arc<AtomicU64>,
    sel: BTreeSet<usize>,
    info: Option<Info>,
    search: String,
    filter: Option<String>,
    status: String,
    msg: Option<Msg<LibMsg>>,
    adding: Option<Arc<Mutex<AddProgress>>>,
    menu: Option<(Pos2, PopupState, bool)>,
    drag: Option<Drag>,
    tree_focus: bool,
    dirty: bool,
    size: Option<egui::Vec2>,
    sort: u8,
    sort_desc: bool,
    /// The "Watched folders" window: list and selected row.
    watch: Option<(Vec<(String, bool)>, Option<usize>)>,
}

enum Out {
    Open(PathBuf),
    Close,
}

impl LibraryWindow {
    pub fn new(prefs: &Prefs) -> rusqlite::Result<Self> {
        let backend = LibraryBackend::open()?;
        let mut collection = prefs.last_library_collection.unwrap_or(COLLECTION_ALL);
        if collection != COLLECTION_ALL && backend.get_collection_name(collection).is_none() {
            collection = COLLECTION_ALL;
        }
        let mut l = LibraryWindow {
            focus: false,
            hovered_drop: false,
            backend,
            collection,
            expanded: HashSet::new(),
            rows: vec![],
            books: vec![],
            covers: HashMap::new(),
            rx: None,
            token: Arc::new(AtomicU64::new(0)),
            sel: BTreeSet::new(),
            info: None,
            search: String::new(),
            filter: None,
            status: String::new(),
            msg: None,
            adding: None,
            menu: None,
            drag: None,
            tree_focus: false,
            dirty: true,
            size: None,
            sort: prefs.lib_sort_key,
            sort_desc: prefs.lib_sort_descending,
            watch: None,
        };
        l.reveal();
        if prefs.scan_watched_on_library_open {
            l.scan_watched();
        }
        Ok(l)
    }

    pub fn modal_open(&self) -> bool {
        self.msg.is_some() || self.adding.is_some() || self.watch.is_some()
    }

    /// Add the new archives of the watched folders.
    pub fn scan_watched(&mut self) -> usize {
        let new = self.backend.find_new_in_watchlist();
        let n = new.len();
        self.add_books(new, None);
        n
    }

    pub fn close(&mut self, prefs: &mut Prefs) {
        self.token.fetch_add(1, Ordering::SeqCst);
        if let Some(a) = &self.adding {
            a.lock().unwrap().cancel = true;
        }
        prefs.last_library_collection = Some(self.collection);
        prefs.lib_sort_key = self.sort;
        prefs.lib_sort_descending = self.sort_desc;
        if let Some(s) = self.size {
            prefs.lib_window_width = s.x;
            prefs.lib_window_height = s.y;
        }
    }

    /// Expand the parents of the selected collection and rebuild the tree.
    fn reveal(&mut self) {
        let mut c = self.backend.get_supercollection(self.collection);
        while let Some(p) = c {
            self.expanded.insert(p);
            c = self.backend.get_supercollection(p);
        }
        self.rebuild_tree();
    }

    fn rebuild_tree(&mut self) {
        fn add(l: &LibraryWindow, rows: &mut Vec<Row>, sup: Option<i64>, depth: usize) {
            for id in l.backend.get_collections_in_collection(sup) {
                let children = !l.backend.get_collections_in_collection(Some(id)).is_empty();
                rows.push(Row { id, name: l.backend.get_collection_name(id).unwrap_or_default(), depth, children });
                if l.expanded.contains(&id) {
                    add(l, rows, Some(id), depth + 1);
                }
            }
        }
        let mut rows = vec![Row { id: COLLECTION_ALL, name: tr("All books"), depth: 0, children: false }];
        add(self, &mut rows, None, 0);
        self.rows = rows;
    }

    fn select_collection(&mut self, id: i64) {
        if self.collection != id {
            self.collection = id;
            self.dirty = true;
        }
    }

    fn current(&self) -> Option<i64> {
        (self.collection != COLLECTION_ALL).then_some(self.collection)
    }

    /// Reload the list of books and fetch missing covers in a thread.
    fn reload(&mut self, ctx: &Context) {
        self.dirty = false;
        self.books = self.backend.get_books_sorted(self.current(), self.filter.as_deref(), self.sort, self.sort_desc);
        self.sel.clear();
        self.info = None;
        let want: Vec<(i64, String)> =
            self.books.iter().filter(|b| !self.covers.contains_key(b)).filter_map(|b| Some((*b, self.backend.get_book_path(*b)?))).collect();
        let token = self.token.fetch_add(1, Ordering::SeqCst) + 1;
        let (tx, rx) = crossbeam_channel::unbounded();
        self.rx = Some(rx);
        let (cur, ctx) = (self.token.clone(), ctx.clone());
        std::thread::spawn(move || {
            for (id, path) in want {
                if cur.load(Ordering::SeqCst) != token {
                    return;
                }
                let img = crate::thumbnail::get_thumbnail(Path::new(&path), true, &cover_dir()).unwrap_or_else(|| crate::filehandler::missing_image().img);
                // Covers are stored at 128 px; the slider scales them down.
                let (w, h) = imageops::fit_in_rectangle_size(img.width(), img.height(), 85, 128, false, 0);
                let img = imageops::resize(&img, w, h);
                let ci = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
                if tx.send((token, id, ci)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
    }

    fn update_info(&mut self) {
        self.info = self.sel.iter().next().and_then(|i| self.books.get(*i)).map(|&b| {
            let mut lines = Vec::new();
            if let Some(p) = self.backend.get_book_pages(b) {
                lines.push(fmt1("%d pages", &p));
            }
            if let (Some(f), Some(s)) = (self.backend.get_book_format(b).and_then(ArchiveType::from_int), self.backend.get_book_size(b)) {
                lines.push(format!("{}, {}", archive::get_name(f), format_mib(s as u64)));
            }
            if let Some(p) = self.backend.get_book_path(b) {
                lines.push(Path::new(&p).parent().map(|d| d.display().to_string()).unwrap_or_default());
            }
            Info { name: self.backend.get_book_name(b).unwrap_or_default(), lines }
        });
    }

    fn selected_books(&self) -> Vec<i64> {
        self.sel.iter().filter_map(|i| self.books.get(*i).copied()).collect()
    }

    pub fn add_books(&mut self, paths: Vec<PathBuf>, coll: Option<i64>) {
        if paths.is_empty() || self.adding.is_some() {
            return;
        }
        let prog = Arc::new(Mutex::new(AddProgress { total: paths.len(), ..Default::default() }));
        self.adding = Some(prog.clone());
        std::thread::spawn(move || {
            match LibraryBackend::open() {
                Ok(b) => {
                    for p in paths {
                        {
                            let mut g = prog.lock().unwrap();
                            if g.cancel {
                                break;
                            }
                            g.current = p.display().to_string();
                        }
                        let ok = b.add_book(&p, coll);
                        let mut g = prog.lock().unwrap();
                        g.done += 1;
                        g.added += ok as usize;
                    }
                }
                Err(e) => eprintln!("! {e}"),
            }
            prog.lock().unwrap().finished = true;
        });
    }

    fn ask(&mut self, primary: &str, secondary: &str, buttons: Buttons, entry: Option<String>, action: LibMsg) {
        self.msg = Some(Msg { icon: "dialog-question", primary: tr(primary), secondary: tr(secondary), buttons, entry, secret: false, check: None, action });
    }

    fn remove_selected_from_collection(&mut self) {
        let Some(c) = self.current() else { return };
        let books = self.selected_books();
        if books.is_empty() {
            return;
        }
        for b in &books {
            self.backend.remove_book_from_collection(*b, c);
        }
        let name = self.backend.get_collection_name(c).unwrap_or_default();
        self.status = pyfmt(&tr("Removed %(num)d book(s) from '%(collection)s'."), &[], &[("num", &books.len()), ("collection", &name)]);
        self.dirty = true;
    }

    fn answer(&mut self, m: Msg<LibMsg>) {
        let name = m.entry.unwrap_or_default();
        let exists = |l: &Self, msg: String| {
            if l.backend.get_collection_by_name(&name).is_some() {
                format!("{} {}", msg, tr("A collection by that name already exists."))
            } else {
                msg
            }
        };
        match m.action {
            LibMsg::AddCollection if !name.is_empty() => {
                if self.backend.add_collection(&name) {
                    if let Some(c) = self.backend.get_collection_by_name(&name) {
                        self.select_collection(c);
                    }
                } else {
                    self.status = exists(self, fmt1("Could not add a new collection called '%s'.", &name));
                }
            }
            LibMsg::Rename(c) if !name.is_empty() => {
                if !self.backend.rename_collection(c, &name) {
                    self.status = exists(self, fmt1("Could not change the name to '%s'.", &name));
                }
            }
            LibMsg::RemoveCollection(c) => {
                self.backend.remove_collection(c);
                self.select_collection(COLLECTION_ALL);
            }
            LibMsg::RemoveBooks(v) => {
                for b in &v {
                    self.backend.remove_book(*b);
                    self.covers.remove(b);
                }
                self.status = fmt1("Removed %d book(s) from the library.", &v.len());
                self.dirty = true;
            }
            _ => {}
        }
        self.rebuild_tree();
    }

    fn confirm_remove_collection(&mut self) {
        if let Some(c) = self.current() {
            self.ask(
                "Remove collection from the library?",
                "The selected collection will be removed from the library (but the books and subcollections in it will remain). Are you sure that you want to continue?",
                Buttons::YesNo,
                None,
                LibMsg::RemoveCollection(c),
            );
        }
    }

    fn open_selected(&self) -> Option<Out> {
        let b = self.selected_books();
        Some(Out::Open(PathBuf::from(self.backend.get_book_path(*b.first()?)?)))
    }

    /// What dropping <d> on collection row <target> means: the status text,
    /// or None if the drop is not acceptable.
    fn drop_text(&self, d: &Drag, target: Option<i64>) -> Option<String> {
        match d {
            Drag::Collection(src) => {
                let dest = match target {
                    None => None,
                    Some(COLLECTION_ALL) => return None,
                    Some(t) => Some(t),
                };
                if dest.is_some_and(|t| self.backend.is_ancestor_or_self(*src, t)) || self.backend.get_supercollection(*src) == dest {
                    return None;
                }
                let dn = dest.and_then(|t| self.backend.get_collection_name(t)).unwrap_or_else(|| tr("Root"));
                let sn = self.backend.get_collection_name(*src)?;
                Some(pyfmt(&tr("Put the collection '%(subcollection)s' in the collection '%(supercollection)s'."), &[], &[("subcollection", &sn), ("supercollection", &dn)]))
            }
            Drag::Books(_) => {
                let t = target.filter(|t| *t != COLLECTION_ALL && *t != self.collection)?;
                let dn = self.backend.get_collection_name(t)?;
                Some(match self.current() {
                    None => fmt1("Add books to '%s'.", &dn),
                    Some(c) => pyfmt(
                        &tr("Move books from '%(source collection)s' to '%(destination collection)s'."),
                        &[],
                        &[("source collection", &self.backend.get_collection_name(c).unwrap_or_default()), ("destination collection", &dn)],
                    ),
                })
            }
        }
    }

    fn do_drop(&mut self, d: Drag, target: Option<i64>) {
        if self.drop_text(&d, target).is_none() {
            return;
        }
        match (d, target) {
            (Drag::Collection(s), t) => {
                self.backend.add_collection_to_collection(s, t);
                if let Some(t) = t {
                    self.expanded.insert(t);
                }
                self.rebuild_tree();
            }
            (Drag::Books(v), Some(t)) => {
                for b in v {
                    self.backend.add_book_to_collection(b, t);
                    if let Some(c) = self.current() {
                        self.backend.remove_book_from_collection(b, c);
                    }
                }
                self.dirty = true;
            }
            _ => {}
        }
        self.status.clear();
    }

    fn tree(&mut self, ui: &mut Ui, r: Rect) {
        let rh = 21.0;
        let mut toggle = None;
        let mut pick = None;
        let mut menu = None;
        let mut begin = None;
        let mut hover = None;
        scrolled(ui, Id::unique("lib-tree"), r, gtk::base(), self.rows.len() as f32 * rh, 42.0, |ui, cr| {
            let ptr = ui.ctx().pointer_hover_pos();
            for (i, row) in self.rows.iter().enumerate() {
                let rr = Rect::from_min_size(cr.min + vec2(0.0, i as f32 * rh), vec2(cr.width(), rh));
                let resp = ui.interact(rr, Id::unique(("coll", row.id)), Sense::click_and_drag());
                let ex = Rect::from_min_size(rr.min + vec2(row.depth as f32 * 18.0, 0.0), vec2(18.0, rh));
                let on_exp = row.children && resp.interact_pointer_pos().is_some_and(|p| ex.contains(p));
                if resp.double_clicked() && row.children || resp.clicked() && on_exp {
                    toggle = Some(row.id);
                } else if resp.clicked() || resp.secondary_clicked() {
                    pick = Some(row.id);
                }
                if resp.secondary_clicked() {
                    menu = resp.interact_pointer_pos();
                }
                if resp.drag_started() && row.id != COLLECTION_ALL {
                    begin = Some(row.id);
                }
                let over = ptr.is_some_and(|p| rr.contains(p) && ui.clip_rect().contains(p));
                if over {
                    hover = Some(row.id);
                }
                let on = row.id == self.collection;
                list_row_bg(ui, rr, i, on);
                if over && self.drag.as_ref().is_some_and(|d| self.drop_text(d, Some(row.id)).is_some()) {
                    gtk::border(ui.painter(), rr, 0.0, Color32::BLACK);
                }
                let fg = if on { gtk::sel_fg() } else { fg() };
                if row.children {
                    let d = if self.expanded.contains(&row.id) { gtk::Dir::Down } else { gtk::Dir::Right };
                    gtk::arrow(ui.painter(), ex.center(), 8.0, d, fg);
                }
                let f = if row.id == COLLECTION_ALL { gtk::font_bold() } else { gtk::font() };
                let x = ex.right() + 4.0;
                let n = gtk::ellipsize_middle(&ui.ctx().clone(), &row.name, &f, rr.right() - x - 4.0);
                ui.painter().text(pos2(x, rr.center().y), Align2::LEFT_CENTER, n, f, fg);
            }
        });
        if pick.is_some() || toggle.is_some() {
            self.tree_focus = true;
        }
        if let Some(t) = toggle {
            if !self.expanded.remove(&t) {
                self.expanded.insert(t);
            }
            self.rebuild_tree();
        }
        if let Some(p) = pick {
            self.select_collection(p);
        }
        if let Some(p) = menu {
            self.menu = Some((p, PopupState::default(), true));
        }
        if let Some(b) = begin {
            self.drag = Some(Drag::Collection(b));
        }
        // Drag-and-drop feedback and drop.
        if let Some(d) = self.drag.clone() {
            let inside = ui.ctx().pointer_hover_pos().is_some_and(|p| r.contains(p));
            let dragging_coll = matches!(d, Drag::Collection(_));
            let valid = inside && (hover.is_some() || dragging_coll);
            self.status = if valid { self.drop_text(&d, hover).unwrap_or_default() } else { String::new() };
            if !ui.input(|i| i.pointer.any_down()) {
                self.drag = None;
                if valid {
                    self.do_drop(d, hover);
                }
            }
        }
    }

    fn book_area(&mut self, ui: &mut Ui, r: Rect, size: f32, icons: &Icons) -> Option<Out> {
        let cell = vec2((size * 0.67).floor() + 10.0, size + 10.0);
        let cols = (((r.width() - gtk::SCROLLBAR_W - 8.0) / cell.x) as usize).max(1);
        let rows = self.books.len().div_ceil(cols);
        let mut out = None;
        let mut sel = self.sel.clone();
        let mut begin = None;
        let mut menu = None;
        let (books, covers) = (&self.books, &self.covers);
        scrolled(ui, Id::unique("lib-books"), r, Color32::BLACK, rows as f32 * cell.y + 12.0, 90.0, |ui, cr| {
            let bg = ui.interact(cr, Id::unique("lib-books-bg"), Sense::click());
            if bg.clicked() {
                sel.clear();
            }
            for (i, b) in books.iter().enumerate() {
                let c = Rect::from_min_size(cr.min + vec2((i % cols) as f32 * cell.x + 4.0, (i / cols) as f32 * cell.y + 6.0), cell);
                if !c.intersects(ui.clip_rect()) {
                    continue;
                }
                let resp = ui.interact(c, Id::unique(("book", *b)), Sense::click_and_drag());
                if resp.double_clicked() {
                    sel = BTreeSet::from([i]);
                    out = Some(i);
                } else if resp.clicked() {
                    click_select(ui, &mut sel, i);
                }
                if (resp.secondary_clicked() || resp.drag_started()) && !sel.contains(&i) {
                    sel = BTreeSet::from([i]);
                }
                if resp.secondary_clicked() {
                    menu = resp.interact_pointer_pos();
                }
                if resp.drag_started() {
                    begin = Some(());
                }
                if sel.contains(&i) {
                    gtk::selected_bg(ui.painter(), c.shrink(1.0), 2.0);
                }
                match covers.get(b) {
                    Some(t) => {
                        let full = t.resolution_vec2();
                        let k = ((cell.x - 10.0) / full.x).min((cell.y - 10.0) / full.y).min(1.0);
                        let cr = Rect::from_center_size(c.center(), full * k);
                        ui.painter().rect_filled(cr.expand(1.0), egui::CornerRadius::ZERO, Color32::WHITE);
                        ui.painter().image(t.id(), cr, UV, Color32::WHITE);
                    }
                    None => {
                        if let Some(t) = icons.get("comix-archive") {
                            ui.painter().image(t.id(), Rect::from_center_size(c.center(), vec2(16.0, 16.0)), UV, Color32::from_white_alpha(120));
                        }
                    }
                }
            }
        });
        if sel != self.sel {
            self.sel = sel;
            self.tree_focus = false;
            self.update_info();
        }
        if begin.is_some() {
            self.drag = Some(Drag::Books(self.selected_books()));
        }
        if let Some(p) = menu {
            self.tree_focus = false;
            self.menu = Some((p, PopupState::default(), false));
        }
        out.and_then(|_| self.open_selected())
    }

    fn controls(&mut self, ui: &mut Ui, r: Rect, prefs: &mut Prefs, icons: &Icons) -> Option<Out> {
        let mut out = None;
        let inner = r.shrink(10.0);
        let mk = |r: Rect, l: egui::Layout| egui::UiBuilder::new().max_rect(r).layout(l);
        let lr = egui::Layout::left_to_right(egui::Align::Center);
        let iw = 350.0f32.min(inner.width() * 0.42);
        let ib = Rect::from_min_size(inner.min, vec2(iw, inner.height()));
        let ctx = ui.ctx().clone();
        gtk::info_box(&mut ui.new_child(egui::UiBuilder::new().max_rect(ib)), ib.size(), |ui| {
            if let Some(i) = &self.info {
                gtk::bold_label(ui, &gtk::ellipsize_middle(&ctx, &i.name, &gtk::font_bold(), iw - 24.0));
                for l in &i.lines {
                    gtk::label(ui, &gtk::ellipsize_middle(&ctx, l, &gtk::font(), iw - 24.0));
                }
            }
        });
        let right = Rect::from_min_max(pos2(ib.right() + 12.0, inner.top()), inner.max);
        // Search entry and cover size.
        let top = Rect::from_min_size(right.min, vec2(right.width(), 27.0));
        let mut ui1 = ui.new_child(mk(top, lr));
        gtk::label(&mut ui1, &format!("{}:", tr("Search")));
        let cs = format!("{}:", tr("Cover size"));
        let ew = (ui1.available_width() - gtk::text_width(ui, &cs, gtk::font()) - 150.0 - 40.0).max(60.0);
        let resp = gtk::entry(&mut ui1, "lib-search", &mut self.search, ew);
        if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            self.filter = (!self.search.is_empty()).then(|| self.search.clone());
            self.dirty = true;
        }
        resp.on_hover_text(tr("Display only those books that have the specified text string in their full path. The search is not case sensitive."));
        ui1.add_space(10.0);
        gtk::label(&mut ui1, &cs);
        let mut v = prefs.library_cover_size as f64;
        if gtk::hscale(&mut ui1, "cover", &mut v, 50.0, 128.0, 150.0, None, true).0 {
            prefs.library_cover_size = v as u32;
        }
        // Order of the books and watched folders.
        let mid = Rect::from_min_size(pos2(right.left(), top.bottom() + 12.0), vec2(right.width(), 27.0));
        let mut ui3 = ui.new_child(mk(mid, lr));
        gtk::label(&mut ui3, &format!("{}:", tr("Sort by")));
        let items = [tr("Path"), tr("Name"), tr("Size"), tr("Date added")];
        let mut s = self.sort as usize;
        if gtk::combo(&mut ui3, "lib-sort", &mut s, &items, 130.0) {
            self.sort = s as u8;
            self.dirty = true;
        }
        if gtk::check(&mut ui3, &mut self.sort_desc, &tr("Descending"), true).changed() {
            self.dirty = true;
        }
        ui3.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // In a narrow window only the icon fits next to the sort controls.
            let label = tr("Watched folders...");
            let text_w = ui.fonts_mut(|f| f.layout_no_wrap(label.clone(), egui::FontId::proportional(13.0), egui::Color32::BLACK).size().x);
            let label = if ui.available_width() < text_w + 48.0 { String::new() } else { label };
            let b = gtk::button(ui, icons.get("folder"), &label, true);
            if b.on_hover_text(tr("Folders whose new books are added to the library automatically.")).clicked() {
                self.watch = Some((self.backend.get_watchlist(), None));
            }
        });
        // Buttons.
        let bot = Rect::from_min_max(pos2(right.left(), right.bottom() - 30.0), right.max);
        let mut ui2 = ui.new_child(mk(bot, lr));
        ui2.spacing_mut().item_spacing.x = 10.0;
        let b = gtk::button(&mut ui2, icons.get("add"), &tr("Add books"), true);
        if b.on_hover_text(tr("Add more books to the library.")).clicked() {
            let mut d = rfd::FileDialog::new().set_title(tr("Add books"));
            let dir = Path::new(&prefs.path_of_last_browsed_in_filechooser);
            if dir.is_dir() {
                d = d.set_directory(dir);
            }
            d = d.add_filter(tr("All Archives"), archive::ARCHIVE_EXTS).add_filter(tr("All files"), &["*"]);
            if let Some(v) = d.pick_files() {
                if let Some(p) = v.first().and_then(|p| p.parent()) {
                    prefs.path_of_last_browsed_in_filechooser = p.to_string_lossy().into_owned();
                }
                let c = self.current().filter(|_| prefs.auto_add_books_into_collections);
                self.add_books(v, c);
            }
        }
        let b = gtk::button(&mut ui2, icons.get("add"), &tr("Add collection"), true);
        if b.on_hover_text(tr("Add a new empty collection.")).clicked() {
            self.ask("Add new collection?", "Please enter a name for the new collection.", Buttons::OkCancel, Some(tr("New collection")), LibMsg::AddCollection);
        }
        ui2.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let b = gtk::button(ui, icons.get("open"), &tr("Open"), self.sel.len() == 1);
            if b.on_hover_text(tr("Open the selected book.")).clicked() {
                out = self.open_selected();
            }
        });
        out
    }

    fn popup(&mut self, ctx: &Context, icons: &Icons) -> Option<Out> {
        let (pos, mut st, tree) = self.menu.take()?;
        let real = self.current().is_some();
        let a = |n: u32, l: &str, ic: Option<&'static str>, s: bool| Item::act(Act::Custom(n), tr(l), ic, "", s);
        let items = if tree {
            vec![
                a(M_RENAME, "Rename...", None, real),
                a(M_DUPLICATE, "Duplicate collection", Some("copy"), real),
                Item::Sep,
                a(M_REMOVE_COLL, "Remove collection...", Some("remove"), real),
            ]
        } else {
            vec![
                a(M_OPEN, "Open", Some("open"), self.sel.len() == 1),
                Item::Sep,
                a(M_REMOVE_FROM_COLL, "Remove from this collection", Some("remove"), real),
                a(M_REMOVE_BOOKS, "Remove from the library...", Some("delete"), true),
            ]
        };
        match menu::show_popup(ctx, Id::unique("lib-menu"), pos, &items, icons, &mut st, None) {
            MenuResult::None => self.menu = Some((pos, st, tree)),
            MenuResult::Close => {}
            MenuResult::Act(Act::Custom(n)) => match n {
                M_OPEN => return self.open_selected(),
                M_REMOVE_FROM_COLL => self.remove_selected_from_collection(),
                M_REMOVE_BOOKS => {
                    let b = self.selected_books();
                    self.ask(
                        "Remove books from the library?",
                        "The selected books will be removed from the library (but the original files will be untouched). Are you sure that you want to continue?",
                        Buttons::YesNo,
                        None,
                        LibMsg::RemoveBooks(b),
                    );
                }
                M_RENAME => {
                    let c = self.collection;
                    let name = self.backend.get_collection_name(c);
                    self.ask("Rename collection?", "Please enter a new name for the selected collection.", Buttons::OkCancel, name, LibMsg::Rename(c));
                }
                M_DUPLICATE => {
                    if self.backend.duplicate_collection(self.collection) {
                        self.rebuild_tree();
                    } else {
                        self.status = tr("Could not duplicate collection.");
                    }
                }
                M_REMOVE_COLL => self.confirm_remove_collection(),
                _ => {}
            },
            _ => {}
        }
        None
    }

    fn ui(&mut self, ui: &mut Ui, prefs: &mut Prefs, icons: &Icons) -> Option<Out> {
        let ctx = ui.ctx().clone();
        let full = ui.max_rect();
        self.size = Some(full.size());
        gtk::dialog_bg(ui);
        if self.modal_open() {
            ui.disable();
        }
        if let Some(rx) = &self.rx {
            let cur = self.token.load(Ordering::SeqCst);
            for (t, id, ci) in rx.try_iter().take(64) {
                if t == cur {
                    self.covers.insert(id, ctx.load_texture("cover", ci, TextureOptions::LINEAR));
                }
            }
        }
        if RECENT_CHANGED.swap(false, Ordering::SeqCst) {
            self.rebuild_tree();
            self.dirty |= self.current().is_some() && self.current() == self.backend.get_collection_by_name(&crate::library::recent_name());
        }
        if self.dirty {
            self.reload(&ctx);
        }
        let dropped: Vec<PathBuf> = ui.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        let c = self.current();
        self.add_books(dropped, c);

        let status = Rect::from_min_max(pos2(full.left(), full.bottom() - STATUSBAR_H), full.max);
        let ctl = Rect::from_min_max(pos2(full.left(), status.top() - 128.0), pos2(full.right(), status.top()));
        let tw = 217.0f32.min(full.width() * 0.4);
        let tree = Rect::from_min_max(full.min, pos2(full.left() + tw, ctl.top()));
        let area = Rect::from_min_max(pos2(tree.right(), full.top()), pos2(full.right(), ctl.top()));
        let mut out = self.book_area(ui, area, prefs.library_cover_size as f32, icons);
        self.tree(ui, tree);
        out = self.controls(ui, ctl, prefs, icons).or(out);
        gtk::hline(ui.painter(), status.left(), status.right(), status.top(), shade(bg(), 0.8));
        ui.painter().text(status.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, &self.status, gtk::font(), fg());
        gtk::resize_grip(ui.painter(), status);
        if let (Some(Drag::Books(v)), Some(p)) = (&self.drag, ctx.pointer_hover_pos()) {
            // Cover under the pointer, plus a red badge for several books.
            let fp = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("lib-drag")));
            if let Some(t) = v.first().and_then(|b| self.covers.get(b)) {
                let r = Rect::from_min_size(p + vec2(6.0, 6.0), t.resolution_vec2() / 2.0);
                fp.rect_filled(r.expand(1.0), egui::CornerRadius::ZERO, Color32::WHITE);
                fp.image(t.id(), r, UV, Color32::WHITE);
                if v.len() > 1 {
                    fp.circle(r.right_bottom(), 12.0, Color32::from_rgb(128, 0, 0), egui::Stroke::new(1.0, Color32::WHITE));
                    fp.text(r.right_bottom(), Align2::CENTER_CENTER, v.len().to_string(), gtk::font_small(), Color32::WHITE);
                }
            }
        }
        let typing = ctx.memory(|m| m.focused().is_some());
        if !self.modal_open() && !typing && self.menu.is_none() {
            if ui.input(|i| i.key_pressed(Key::Delete)) {
                if self.tree_focus { self.confirm_remove_collection() } else { self.remove_selected_from_collection() }
            }
            if ui.input(|i| i.key_pressed(Key::Enter)) && self.sel.len() == 1 {
                out = self.open_selected();
            }
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                out = Some(Out::Close);
            }
        }
        out = self.popup(&ctx, icons).or(out);
        if ui.input(|i| i.viewport().close_requested()) {
            out = Some(Out::Close);
        }
        out
    }
}

impl App {
    pub fn show_library(&mut self, ctx: &Context) {
        let Some(mut l) = self.library.take() else { return };
        if std::mem::take(&mut l.focus) {
            focus_window(ctx, "library");
        }
        let size = if self.prefs.lib_window_width > 100.0 { vec2(self.prefs.lib_window_width, self.prefs.lib_window_height) } else { vec2(910.0, 680.0) };
        let b = ViewportBuilder::default().with_title(tr("Library")).with_inner_size(size).with_min_inner_size(vec2(640.0, 400.0)).with_icon(crate::icons::app_icon_data());
        let mut out = ctx.show_viewport_immediate(ViewportId::from_hash_of(("comix", "library")), b, |ui, _| l.ui(ui, &mut self.prefs, &self.icons));
        if let Some(mut m) = l.msg.take() {
            match show_message(ctx, &self.icons, &mut m) {
                Some(true) => l.answer(m),
                Some(false) => {}
                None => l.msg = Some(m),
            }
        }
        if let Some((mut list, mut sel)) = l.watch.take() {
            let (mut close, mut scan, mut add, mut remove, mut toggle) = (false, false, false, false, false);
            let mut picked = None;
            let icons = self.icons.clone();
            close |= window(ctx, "watch", &tr("Watched folders"), vec2(560.0, 380.0), false, |ui| {
                gtk::dialog_bg(ui);
                with_actions(
                    ui,
                    |ui| {
                        let r = ui.max_rect().shrink(12.0);
                        let text = tr("New books in these folders are added to the library when it opens, or with \"Scan now\".");
                        gtk::wrapped_label(&mut ui.new_child(egui::UiBuilder::new().max_rect(r)), &text, gtk::font(), r.width());
                        let lr = Rect::from_min_max(pos2(r.left(), r.top() + 44.0), pos2(r.right(), r.bottom() - 30.0));
                        let cr = Rect::from_min_max(pos2(r.left(), lr.bottom() + 6.0), r.max);
                        let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(cr).layout(egui::Layout::left_to_right(egui::Align::Center)));
                        let mut rec = sel.and_then(|i| list.get(i)).map(|w| w.1).unwrap_or(false);
                        toggle = gtk::check(&mut cui, &mut rec, &tr("Include subfolders"), sel.is_some()).changed();
                        let rh = 22.0;
                        scrolled(ui, Id::unique("watch-list"), lr, gtk::base(), list.len() as f32 * rh, 44.0, |ui, cr| {
                            for (i, (p, rec)) in list.iter().enumerate() {
                                let rr = Rect::from_min_size(cr.min + vec2(0.0, i as f32 * rh), vec2(cr.width(), rh));
                                if ui.interact(rr, Id::unique(("watch", i)), Sense::click()).clicked() {
                                    picked = Some(i);
                                }
                                list_row_bg(ui, rr, i, sel == Some(i));
                                let fg = if sel == Some(i) { gtk::sel_fg() } else { fg() };
                                let label = if *rec { format!("{}   ({})", p, tr("with subfolders")) } else { p.clone() };
                                let label = gtk::ellipsize_middle(&ui.ctx().clone(), &label, &gtk::font(), rr.width() - 12.0);
                                ui.painter().text(pos2(rr.left() + 6.0, rr.center().y), Align2::LEFT_CENTER, label, gtk::font(), fg);
                            }
                        });
                    },
                    |ui| {
                        add = gtk::button(ui, icons.get("add"), &tr("Add folder..."), true).clicked();
                        remove = gtk::button(ui, icons.get("remove"), &tr("Remove"), sel.is_some()).clicked();
                    },
                    |ui| {
                        close |= gtk::button(ui, icons.get("stop"), &crate::i18n::trm("_Close"), true).clicked();
                        scan = gtk::button(ui, icons.get("refresh"), &tr("Scan now"), !list.is_empty()).clicked();
                    },
                );
            });
            if picked.is_some() {
                sel = picked;
            }
            if add {
                if let Some(d) = rfd::FileDialog::new().set_title(tr("Add folder...")).pick_folder() {
                    l.backend.add_watch(&d, true);
                }
            }
            if let (true, Some(i)) = (remove, sel) {
                if let Some(w) = list.get(i) {
                    l.backend.remove_watch(&w.0);
                }
                sel = None;
            }
            if let (true, Some(w)) = (toggle, sel.and_then(|i| list.get(i))) {
                l.backend.add_watch(Path::new(&w.0), !w.1);
            }
            list = l.backend.get_watchlist();
            if scan {
                let n = l.scan_watched();
                l.status = if n == 0 { tr("There are no new books in the watched folders.") } else { fmt1("Adding %d new book(s)...", &n) };
                close = true;
            }
            if !close {
                l.watch = Some((list, sel));
            }
        }
        if let Some(a) = l.adding.clone() {
            let g = a.lock().unwrap().clone();
            let rows = [(tr("Added books"), g.added.to_string())];
            let frac = g.done as f32 / g.total.max(1) as f32;
            if progress_window(ctx, &self.icons, &tr("Adding books"), &rows, frac, &fmt1("Adding '%s'...", &g.current)) {
                a.lock().unwrap().cancel = true;
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
            if g.finished {
                l.adding = None;
                l.dirty = true;
                out = None;
            }
        }
        match out {
            None => self.library = Some(l),
            Some(o) => {
                l.close(&mut self.prefs);
                if let Out::Open(p) = o {
                    self.open_file(&p, 1);
                }
            }
        }
    }
}
