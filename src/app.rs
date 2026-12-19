//! app.rs - The Comix main window (port of main.py, ui.py, event.py,
//! thumbbar.py, status.py, lens.py, slideshow.py and cursor.py).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{pos2, vec2, Align2, Color32, ColorImage, Context, CornerRadius, CursorIcon, Id, Key, Pos2, Rect, Sense, TextureHandle, TextureOptions, Ui, Vec2, ViewportCommand};
use image::RgbaImage;

use crate::bookmarks::{Bookmark, BookmarksStore, RecentFiles};
use crate::filehandler::{Entry, FileHandler, Nav};
use crate::gtk::{self, shade, BG, FG};
use crate::i18n::{pyfmt, tr, trm};
use crate::icons::Icons;
use crate::imageops::{self, Enhance};
use crate::menu::{self, Act, Item, MenuResult, PopupState};
use crate::prefs::{self, Prefs, ZOOM_MODE_BEST, ZOOM_MODE_HEIGHT, ZOOM_MODE_MANUAL, ZOOM_MODE_WIDTH};

pub const MENUBAR_H: f32 = 25.0;
pub const TOOLBAR_H: f32 = 38.0;
pub const STATUSBAR_H: f32 = 22.0;

#[derive(Clone, Copy, PartialEq)]
pub enum HBound {
    First,
    Second,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Fixed {
    Left,
    Middle,
    Right,
    StartFirst,
    EndFirst,
    StartSecond,
    EndSecond,
    Top,
    Bottom,
}

/// Which popup menu is open.
#[derive(Clone, Copy, PartialEq)]
pub enum OpenMenu {
    Bar(usize),
    Context(Pos2),
}

struct Thumb {
    tex: Option<TextureHandle>,
}

pub struct ThumbBar {
    thumbs: Vec<Thumb>,
    loaded_gen: Option<u64>,
    rx: Option<crossbeam_channel::Receiver<(u64, usize, ColorImage)>>,
    cancel: Arc<AtomicU64>,
    scroll: f32,
    want_select_scroll: bool,
}

pub struct App {
    pub prefs: Prefs,
    pub fh: FileHandler,
    pub icons: std::sync::Arc<Icons>,
    pub bookmarks: BookmarksStore,
    pub recent: RecentFiles,
    pub lang: String,

    pub is_fullscreen: bool,
    pub is_double_page: bool,
    pub is_manga_mode: bool,
    pub is_virtual_double_page: bool,
    pub zoom_mode: u8,
    pub manual_zoom: f64,
    pub enhancer: Enhance,

    // Rendered page(s).
    left_tex: Option<TextureHandle>,
    right_tex: Option<TextureHandle>,
    /// Display sizes in physical pixels.
    left_size: Vec2,
    right_size: Vec2,
    pub left_image: Option<RgbaImage>,
    bg_colour: [u8; 3],
    redraw: Option<(bool, bool)>,
    last_area_px: Vec2,
    hval: f32,
    vval: f32,
    extra_scroll_events: i32,

    // Statusbar
    status_message: Option<String>,
    page_info: String,
    resolution: String,
    status_filename: String,
    title: String,

    pub thumbbar: ThumbBar,
    open_menu: Option<OpenMenu>,
    popup_state: PopupState,

    // Slideshow / cursor / lens
    slideshow_running: bool,
    slideshow_next: Instant,
    last_pointer_move: Instant,
    last_pointer_pos: Option<Pos2>,
    lens_active: bool,
    lens_tex: Option<TextureHandle>,
    lens_key: Option<(i32, i32)>,
    drag_moved: bool,

    pub dialogs: crate::dialogs::Dialogs,
    pub library: Option<crate::librarywin::LibraryWindow>,
    pending_open: Option<(PathBuf, i64)>,
    show_library_on_start: bool,
    started: bool,
    pub quit_requested: bool,
}

impl App {
    pub fn new(ctx: &Context, mut prefs: Prefs, lang: String, open_path: Option<PathBuf>, open_page: i64, fullscreen: bool, show_library: bool) -> Self {
        let icons = std::sync::Arc::new(Icons::load(ctx));
        if !prefs.keep_transformation {
            prefs.rotation = 0;
            prefs.vertical_flip = false;
            prefs.horizontal_flip = false;
        }
        let bg = prefs.bg_rgb8();
        let mut app = App {
            is_fullscreen: false,
            is_double_page: prefs.default_double_page,
            is_manga_mode: prefs.default_manga_mode,
            is_virtual_double_page: false,
            zoom_mode: prefs.default_zoom_mode.min(3),
            manual_zoom: 100.0,
            enhancer: Enhance::default(),
            prefs,
            fh: FileHandler::new(),
            icons,
            bookmarks: BookmarksStore::load(),
            recent: RecentFiles::load(),
            lang,
            left_tex: None,
            right_tex: None,
            left_size: Vec2::ZERO,
            right_size: Vec2::ZERO,
            left_image: None,
            bg_colour: bg,
            redraw: None,
            last_area_px: Vec2::ZERO,
            hval: 0.0,
            vval: 0.0,
            extra_scroll_events: 0,
            status_message: None,
            page_info: String::new(),
            resolution: String::new(),
            status_filename: String::new(),
            title: "Comix".into(),
            thumbbar: ThumbBar { thumbs: vec![], loaded_gen: None, rx: None, cancel: Arc::new(AtomicU64::new(0)), scroll: 0.0, want_select_scroll: false },
            open_menu: None,
            popup_state: PopupState::default(),
            slideshow_running: false,
            slideshow_next: Instant::now(),
            last_pointer_move: Instant::now(),
            last_pointer_pos: None,
            lens_active: false,
            lens_tex: None,
            lens_key: None,
            drag_moved: false,
            dialogs: Default::default(),
            library: None,
            pending_open: open_path.map(|p| (p, open_page)),
            show_library_on_start: show_library,
            started: false,
            quit_requested: false,
        };
        if app.prefs.default_fullscreen || fullscreen {
            app.set_fullscreen(ctx, true);
        }
        app
    }

    // ------------------------------------------------------------------
    // State helpers
    // ------------------------------------------------------------------

    /// True if two pages are currently displayed.
    pub fn displayed_double(&self) -> bool {
        self.is_double_page
            && !self.is_virtual_double_page
            && self.fh.file_loaded
            && self.fh.get_current_page() != self.fh.get_number_of_pages()
    }

    fn bars_hidden(&self) -> bool {
        self.prefs.hide_all || (self.is_fullscreen && self.prefs.hide_all_in_fullscreen)
    }

    pub fn draw_image(&mut self, at_bottom: bool, scroll: bool) {
        if self.redraw.is_none() {
            self.redraw = Some((at_bottom, scroll));
        }
    }

    pub fn set_message(&mut self, m: String) {
        self.status_message = Some(m);
    }

    pub fn open_file(&mut self, path: &Path, start_page: i64) {
        let r = self.fh.open_file(path, start_page, self.is_double_page, &self.prefs);
        self.status_message = None;
        if let Err(m) = r {
            self.set_message(m);
            if !self.fh.file_loaded {
                self.clear();
            }
        }
        if self.fh.file_loaded && self.prefs.store_recent_file_info {
            self.recent.add(path);
        }
        if let Some(parent) = path.parent() {
            self.prefs.path_of_last_browsed_in_filechooser = parent.to_string_lossy().into_owned();
        }
        self.dialogs.on_file_changed();
        self.thumbbar_clear();
        self.new_page(false);
    }

    pub fn close_file(&mut self) {
        self.fh.close_file();
        self.clear();
        self.dialogs.on_file_changed();
    }

    /// Clear the displayed data ("close" the file).
    fn clear(&mut self) {
        self.left_tex = None;
        self.right_tex = None;
        self.left_image = None;
        self.left_size = Vec2::ZERO;
        self.right_size = Vec2::ZERO;
        self.thumbbar_clear();
        self.title = "Comix".into();
        self.status_message = Some(String::new());
        self.page_info.clear();
        self.resolution.clear();
        self.status_filename.clear();
        self.bg_colour = self.prefs.bg_rgb8();
        if self.slideshow_running {
            self.slideshow_running = false;
        }
    }

    fn new_page(&mut self, at_bottom: bool) {
        if !self.prefs.keep_transformation {
            self.prefs.rotation = 0;
            self.prefs.horizontal_flip = false;
            self.prefs.vertical_flip = false;
        }
        self.thumbbar.want_select_scroll = true;
        self.draw_image(at_bottom, true);
    }

    fn handle_nav(&mut self, nav: Nav, at_bottom: bool) {
        match nav {
            Nav::Changed => self.new_page(at_bottom),
            Nav::Same => {}
            Nav::OpenFile(p, page) => self.open_file(&p, page),
        }
    }

    pub fn next_page(&mut self) {
        let dd = self.displayed_double();
        let n = self.fh.next_page(dd, &self.prefs);
        self.handle_nav(n, false);
    }

    pub fn previous_page(&mut self) {
        let n = self.fh.previous_page(self.is_double_page, &self.prefs);
        self.handle_nav(n, true);
    }

    pub fn first_page(&mut self) {
        if self.fh.first_page() {
            self.new_page(false);
        }
    }

    pub fn last_page(&mut self) {
        if self.fh.last_page(self.is_double_page, &self.prefs) {
            self.new_page(false);
        }
    }

    pub fn set_page(&mut self, page: usize) {
        if self.fh.set_page(page) {
            self.new_page(false);
        }
    }

    fn set_fullscreen(&mut self, ctx: &Context, on: bool) {
        self.is_fullscreen = on;
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(on));
        self.last_pointer_move = Instant::now();
        self.draw_image(false, false);
    }

    fn update_title(&mut self, ctx: &Context) {
        let mut title = if !self.fh.file_loaded {
            "Comix".to_string()
        } else if self.displayed_double() {
            format!(
                "[{},{} / {}]  {} - Comix",
                self.fh.get_current_page(),
                self.fh.get_current_page() + 1,
                self.fh.get_number_of_pages(),
                self.fh.get_pretty_current_filename()
            )
        } else {
            format!("[{} / {}]  {} - Comix", self.fh.get_current_page(), self.fh.get_number_of_pages(), self.fh.get_pretty_current_filename())
        };
        if self.slideshow_running {
            title = format!("[{}] {}", tr("SLIDESHOW"), title);
        }
        if title != self.title {
            self.title = title.clone();
            ctx.send_viewport_cmd(ViewportCommand::Title(title));
        }
    }

    // ------------------------------------------------------------------
    // Actions
    // ------------------------------------------------------------------

    pub fn sensitive(&self, act: Act) -> bool {
        let loaded = self.fh.file_loaded;
        match act {
            Act::Properties | Act::EditArchive | Act::Close | Act::Slideshow | Act::Rotate90 | Act::Rotate180 | Act::Rotate270
            | Act::FlipHoriz | Act::FlipVert | Act::NextPage | Act::PreviousPage | Act::FirstPage | Act::LastPage | Act::AddBookmark => loaded,
            Act::Comments => loaded && self.fh.get_number_of_comments() > 0,
            Act::ZoomIn | Act::ZoomOut | Act::ZoomOriginal => self.zoom_mode == ZOOM_MODE_MANUAL,
            Act::Toolbar | Act::Menubar | Act::Statusbar | Act::Scrollbar | Act::Thumbnails => !self.prefs.hide_all,
            _ => true,
        }
    }

    pub fn activate(&mut self, ctx: &Context, act: Act) {
        if !self.sensitive(act) {
            return;
        }
        match act {
            Act::NextPage => self.next_page(),
            Act::PreviousPage => self.previous_page(),
            Act::FirstPage => self.first_page(),
            Act::LastPage => self.last_page(),
            Act::ZoomIn => {
                let mut z = self.manual_zoom * 1.15;
                if 95.0 < z && z < 105.0 {
                    z = 100.0;
                }
                if z <= 1000.0 {
                    self.manual_zoom = z;
                    self.draw_image(false, true);
                }
            }
            Act::ZoomOut => {
                let mut z = self.manual_zoom / 1.15;
                if 95.0 < z && z < 105.0 {
                    z = 100.0;
                }
                if z >= 10.0 {
                    self.manual_zoom = z;
                    self.draw_image(false, true);
                }
            }
            Act::ZoomOriginal => {
                self.manual_zoom = 100.0;
                self.draw_image(false, true);
            }
            Act::Close => self.close_file(),
            Act::Quit => self.quit_requested = true,
            Act::Rotate90 => self.rotate(90),
            Act::Rotate180 => self.rotate(180),
            Act::Rotate270 => self.rotate(270),
            Act::FlipHoriz => {
                self.prefs.horizontal_flip = !self.prefs.horizontal_flip;
                self.draw_image(false, true);
            }
            Act::FlipVert => {
                self.prefs.vertical_flip = !self.prefs.vertical_flip;
                self.draw_image(false, true);
            }
            Act::Fullscreen => {
                let on = !self.is_fullscreen;
                self.set_fullscreen(ctx, on);
            }
            Act::DoublePage => {
                self.is_double_page = !self.is_double_page;
                self.draw_image(false, true);
            }
            Act::MangaMode => {
                self.is_manga_mode = !self.is_manga_mode;
                self.draw_image(false, true);
            }
            Act::Toolbar => {
                self.prefs.show_toolbar = !self.prefs.show_toolbar;
                self.draw_image(false, true);
            }
            Act::Menubar => {
                self.prefs.show_menubar = !self.prefs.show_menubar;
                self.draw_image(false, true);
            }
            Act::Statusbar => {
                self.prefs.show_statusbar = !self.prefs.show_statusbar;
                self.draw_image(false, true);
            }
            Act::Scrollbar => {
                self.prefs.show_scrollbar = !self.prefs.show_scrollbar;
                self.draw_image(false, true);
            }
            Act::Thumbnails => {
                self.prefs.show_thumbnails = !self.prefs.show_thumbnails;
                self.draw_image(false, true);
            }
            Act::HideAll => {
                self.prefs.hide_all = !self.prefs.hide_all;
                self.draw_image(false, true);
            }
            Act::KeepTransformation => self.prefs.keep_transformation = !self.prefs.keep_transformation,
            Act::Slideshow => {
                self.slideshow_running = !self.slideshow_running;
                self.slideshow_next = Instant::now() + Duration::from_millis(self.prefs.slideshow_delay as u64);
            }
            Act::Lens => self.lens_active = !self.lens_active,
            Act::BestFit => self.set_zoom_mode(ZOOM_MODE_BEST),
            Act::FitWidth => self.set_zoom_mode(ZOOM_MODE_WIDTH),
            Act::FitHeight => self.set_zoom_mode(ZOOM_MODE_HEIGHT),
            Act::FitManual => self.set_zoom_mode(ZOOM_MODE_MANUAL),
            Act::Open => self.open_filechooser(),
            Act::Library => self.open_library(),
            Act::AddBookmark => self.add_current_to_bookmarks(),
            Act::OpenBookmark(i) => {
                if let Some(b) = self.bookmarks.bookmarks.get(i).cloned() {
                    self.open_file(Path::new(&b.path), b.page as i64);
                }
            }
            Act::OpenRecent(i) => {
                if let Some(f) = self.recent.files.get(i).cloned() {
                    self.open_file(Path::new(&f), 1);
                }
            }
            Act::ClearRecent => self.recent.clear(),
            Act::About
            | Act::Comments
            | Act::EditArchive
            | Act::Properties
            | Act::EnhanceImage
            | Act::ThumbnailMaintenance
            | Act::Preferences
            | Act::EditBookmarks
            | Act::ClearBookmarks => self.dialogs.open(act, &self.fh),
            Act::Custom(_) => {}
        }
    }

    fn rotate(&mut self, deg: u32) {
        self.prefs.rotation = (self.prefs.rotation + deg) % 360;
        self.draw_image(false, true);
    }

    fn set_zoom_mode(&mut self, mode: u8) {
        if self.zoom_mode != mode {
            self.zoom_mode = mode;
            self.draw_image(false, true);
        }
    }

    pub fn add_current_to_bookmarks(&mut self) {
        let Some(path) = self.fh.get_real_path() else { return };
        self.bookmarks.add(Bookmark {
            name: self.fh.get_pretty_current_filename(),
            path: path.to_string_lossy().into_owned(),
            page: self.fh.get_current_page(),
            numpages: self.fh.get_number_of_pages(),
            archive_type: self.fh.archive_type.map(|t| t.to_int()),
        });
        self.bookmarks.save();
    }

    fn open_filechooser(&mut self) {
        let mut d = rfd::FileDialog::new().set_title(tr("Open"));
        let dir = Path::new(&self.prefs.path_of_last_browsed_in_filechooser);
        if dir.is_dir() {
            d = d.set_directory(dir);
        }
        d = d
            .add_filter(tr("All files"), &["*"])
            .add_filter(tr("All Archives"), &["cbz", "cbr", "cbt", "cb7", "zip", "rar", "tar", "gz", "tgz", "bz2", "tbz", "7z"])
            .add_filter(tr("All images"), &["jpg", "jpeg", "png", "gif", "tif", "tiff", "webp", "bmp"])
            .add_filter(tr("ZIP archives"), &["cbz", "zip"])
            .add_filter(tr("RAR archives"), &["cbr", "rar"])
            .add_filter(tr("Tar archives"), &["cbt", "tar", "gz", "tgz", "bz2", "tbz"])
            .add_filter(tr("7z archives"), &["cb7", "7z"]);
        if let Some(p) = d.pick_file() {
            self.open_file(&p, 1);
        }
    }

    pub fn open_library(&mut self) {
        if self.library.is_none() {
            match crate::librarywin::LibraryWindow::new(&self.prefs) {
                Ok(l) => self.library = Some(l),
                Err(e) => self.set_message(format!("! {}", e)),
            }
        } else if let Some(l) = &mut self.library {
            l.focus = true;
        }
    }

    // ------------------------------------------------------------------
    // Menus
    // ------------------------------------------------------------------

    fn menu_titles(&self) -> Vec<String> {
        vec![trm("_File"), trm("_Edit"), trm("_View"), trm("_Go"), trm("_Bookmarks"), trm("_Help")]
    }

    fn i(&self, act: Act, label: &str, icon: Option<&'static str>, accel: &str) -> Item {
        Item::act(act, trm(label), icon, accel, self.sensitive(act))
    }

    fn transform_menu(&self) -> Item {
        Item::Sub {
            label: trm("_Transform"),
            icon: Some("comix-transform"),
            sensitive: true,
            items: vec![
                self.i(Act::Rotate90, "_Rotate 90 degrees CW", Some("comix-rotate-90"), "R"),
                self.i(Act::Rotate270, "Rotat_e 90 degrees CCW", Some("comix-rotate-270"), "Shift+R"),
                self.i(Act::Rotate180, "Rotate 180 de_grees", Some("comix-rotate-180"), ""),
                Item::Sep,
                self.i(Act::FlipHoriz, "Fli_p horizontally", Some("comix-flip-horizontal"), ""),
                self.i(Act::FlipVert, "Flip _vertically", Some("comix-flip-vertical"), ""),
                Item::Sep,
                Item::check(Act::KeepTransformation, trm("_Keep transformation"), "K", self.prefs.keep_transformation, true),
            ],
        }
    }

    fn toolbars_menu(&self) -> Item {
        let s = !self.prefs.hide_all;
        Item::Sub {
            label: trm("T_oolbars"),
            icon: None,
            sensitive: true,
            items: vec![
                Item::check(Act::Menubar, trm("_Menubar"), "", self.prefs.show_menubar, s),
                Item::check(Act::Toolbar, trm("_Toolbar"), "", self.prefs.show_toolbar, s),
                Item::check(Act::Statusbar, trm("St_atusbar"), "", self.prefs.show_statusbar, s),
                Item::check(Act::Scrollbar, trm("S_crollbars"), "", self.prefs.show_scrollbar, s),
                Item::check(Act::Thumbnails, trm("Th_umbnails"), "F9", self.prefs.show_thumbnails, s),
                Item::Sep,
                Item::check(Act::HideAll, trm("H_ide all"), "I", self.prefs.hide_all, true),
            ],
        }
    }

    fn zoom_radios(&self) -> Vec<Item> {
        vec![
            Item::radio(Act::BestFit, trm("_Best fit mode"), "B", self.zoom_mode == ZOOM_MODE_BEST, true),
            Item::radio(Act::FitWidth, trm("Fit _width mode"), "W", self.zoom_mode == ZOOM_MODE_WIDTH, true),
            Item::radio(Act::FitHeight, trm("Fit _height mode"), "H", self.zoom_mode == ZOOM_MODE_HEIGHT, true),
            Item::radio(Act::FitManual, trm("M_anual zoom mode"), "A", self.zoom_mode == ZOOM_MODE_MANUAL, true),
        ]
    }

    fn menu_items(&self, idx: usize) -> Vec<Item> {
        match idx {
            0 => {
                let mut recent: Vec<Item> = self
                    .recent
                    .files
                    .iter()
                    .enumerate()
                    .map(|(i, f)| {
                        let name = Path::new(f).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| f.clone());
                        let icon = if crate::archive::is_image_name(&name) { "comix-image" } else { "comix-archive" };
                        Item::act(Act::OpenRecent(i), format!("{}. {}", i + 1, name), Some(icon), "", true)
                    })
                    .collect();
                if !recent.is_empty() {
                    recent.push(Item::Sep);
                }
                recent.push(Item::act(Act::ClearRecent, tr("Clear recent files"), Some("clear"), "", !self.recent.files.is_empty()));
                vec![
                    self.i(Act::Open, "_Open...", Some("open"), "Ctrl+O"),
                    self.i(Act::Library, "_Library...", Some("comix-library"), "Ctrl+L"),
                    Item::Sep,
                    self.i(Act::EditArchive, "_Edit archive...", Some("edit"), ""),
                    Item::Sep,
                    self.i(Act::Properties, "_Properties", Some("properties"), "Alt+Return"),
                    self.i(Act::Comments, "_View comments...", Some("comix-comments"), "C"),
                    Item::Sep,
                    Item::Sub { label: trm("Open _recent"), icon: None, items: recent, sensitive: true },
                    Item::Sep,
                    self.i(Act::Close, "_Close", Some("stop"), "Ctrl+W"),
                    self.i(Act::Quit, "_Quit", Some("quit"), "Ctrl+Q"),
                ]
            }
            1 => vec![
                self.i(Act::ThumbnailMaintenance, "_Thumbnail maintenance...", Some("comix-thumbnails"), ""),
                self.i(Act::Preferences, "Pr_eferences", Some("preferences"), ""),
            ],
            2 => {
                let mut v = vec![
                    Item::check(Act::Fullscreen, trm("_Fullscreen"), "F", self.is_fullscreen, true),
                    Item::check(Act::DoublePage, trm("_Double page mode"), "D", self.is_double_page, true),
                    Item::check(Act::MangaMode, trm("_Manga mode"), "M", self.is_manga_mode, true),
                    Item::Sep,
                ];
                v.extend(self.zoom_radios());
                v.extend([
                    Item::Sep,
                    self.i(Act::EnhanceImage, "_Enhance image...", Some("comix-enhance-image"), "E"),
                    Item::Sep,
                    Item::check(Act::Lens, trm("Magnifying _glass"), "G", self.lens_active, true),
                    Item::Sep,
                    self.transform_menu(),
                    Item::Sub {
                        label: trm("Manual _Zoom"),
                        icon: Some("comix-zoom"),
                        sensitive: true,
                        items: vec![
                            self.i(Act::ZoomIn, "_Zoom in", None, "+"),
                            self.i(Act::ZoomOut, "Zoom _out", None, "-"),
                            self.i(Act::ZoomOriginal, "O_riginal size", None, "Ctrl+0"),
                        ],
                    },
                    Item::Sep,
                    self.toolbars_menu(),
                ]);
                v
            }
            3 => vec![
                self.i(Act::NextPage, "_Next page", Some("go-next"), "Page Down"),
                self.i(Act::PreviousPage, "_Previous page", Some("go-previous"), "Page Up"),
                self.i(Act::FirstPage, "_First page", Some("go-first"), "Home"),
                self.i(Act::LastPage, "_Last page", Some("go-last"), "End"),
                Item::Sep,
                Item::Action {
                    act: Act::Slideshow,
                    label: trm("Run _slideshow"),
                    icon: Some("play"),
                    accel: "Ctrl+S".into(),
                    sensitive: self.sensitive(Act::Slideshow),
                    kind: menu::Kind::Check(self.slideshow_running),
                },
            ],
            4 => {
                let mut v = vec![
                    self.i(Act::AddBookmark, "_Add bookmark", Some("comix-add-bookmark"), "Ctrl+D"),
                    self.i(Act::EditBookmarks, "_Edit bookmarks...", None, "Ctrl+B"),
                ];
                if !self.bookmarks.bookmarks.is_empty() {
                    v.push(Item::Sep);
                    // Newest first, like the original menu (inserted at the top).
                    for (i, b) in self.bookmarks.bookmarks.iter().enumerate().rev() {
                        let icon = if b.archive_type.is_some() { "comix-archive" } else { "comix-image" };
                        v.push(Item::act(Act::OpenBookmark(i), b.label(), Some(icon), "", true));
                    }
                }
                v.push(Item::Sep);
                v.push(self.i(Act::ClearBookmarks, "_Clear bookmarks...", Some("clear"), ""));
                v
            }
            _ => vec![self.i(Act::About, "_About", Some("about"), "")],
        }
    }

    fn popup_items(&self) -> Vec<Item> {
        let mut v = vec![
            self.i(Act::NextPage, "_Next page", Some("go-next"), "Page Down"),
            self.i(Act::PreviousPage, "_Previous page", Some("go-previous"), "Page Up"),
            Item::Sep,
            Item::check(Act::Fullscreen, trm("_Fullscreen"), "F", self.is_fullscreen, true),
            Item::check(Act::DoublePage, trm("_Double page mode"), "D", self.is_double_page, true),
            Item::check(Act::MangaMode, trm("_Manga mode"), "M", self.is_manga_mode, true),
            Item::Sep,
        ];
        v.extend(self.zoom_radios());
        v.push(Item::Sep);
        v.push(self.transform_menu());
        v.push(self.toolbars_menu());
        v
    }

    // ------------------------------------------------------------------
    // Keyboard (accelerators from ui.py + event.py)
    // ------------------------------------------------------------------

    fn handle_keys(&mut self, ctx: &Context) {
        if ctx.memory(|m| m.focused().is_some()) {
            return;
        }
        let events: Vec<(Key, egui::Modifiers)> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
                    _ => None,
                })
                .collect()
        });
        for (key, m) in events {
            let ctrl = m.command;
            let shift = m.shift;
            let alt = m.alt;
            let act = match key {
                Key::PageDown => Some(Act::NextPage),
                Key::PageUp | Key::Backspace => Some(Act::PreviousPage),
                Key::Home => Some(Act::FirstPage),
                Key::End => Some(Act::LastPage),
                Key::Plus | Key::Equals => Some(Act::ZoomIn),
                Key::Minus => Some(Act::ZoomOut),
                Key::Num0 if ctrl => Some(Act::ZoomOriginal),
                Key::W if ctrl => Some(Act::Close),
                Key::Q if ctrl => Some(Act::Quit),
                Key::O if ctrl => Some(Act::Open),
                Key::L if ctrl => Some(Act::Library),
                Key::S if ctrl => Some(Act::Slideshow),
                Key::D if ctrl => Some(Act::AddBookmark),
                Key::B if ctrl => Some(Act::EditBookmarks),
                Key::Enter if alt => Some(Act::Properties),
                Key::R if shift && !ctrl => Some(Act::Rotate270),
                Key::R if !ctrl => Some(Act::Rotate90),
                Key::F if !ctrl => Some(Act::Fullscreen),
                Key::F11 => Some(Act::Fullscreen),
                Key::D if !ctrl => Some(Act::DoublePage),
                Key::M if !ctrl => Some(Act::MangaMode),
                Key::K if !ctrl => Some(Act::KeepTransformation),
                Key::G if !ctrl => Some(Act::Lens),
                Key::I if !ctrl => Some(Act::HideAll),
                Key::C if !ctrl => Some(Act::Comments),
                Key::E if !ctrl => Some(Act::EnhanceImage),
                Key::B if !ctrl => Some(Act::BestFit),
                Key::W if !ctrl => Some(Act::FitWidth),
                Key::H if !ctrl => Some(Act::FitHeight),
                Key::A if !ctrl => Some(Act::FitManual),
                Key::F9 => Some(Act::Thumbnails),
                _ => None,
            };
            if let Some(a) = act {
                self.activate(ctx, a);
                continue;
            }
            let best = self.zoom_mode == ZOOM_MODE_BEST;
            match key {
                Key::Escape => {
                    if self.is_fullscreen {
                        self.set_fullscreen(ctx, false);
                    }
                }
                Key::ArrowDown => {
                    if best { self.next_page() } else { self.scroll_with_flipping(0.0, 50.0) }
                }
                Key::ArrowUp => {
                    if best { self.previous_page() } else { self.scroll_with_flipping(0.0, -50.0) }
                }
                Key::ArrowRight => {
                    if best { self.next_page() } else { self.scroll_with_flipping(50.0, 0.0) }
                }
                Key::ArrowLeft => {
                    if best { self.previous_page() } else { self.scroll_with_flipping(-50.0, 0.0) }
                }
                Key::Space => self.space_key(shift),
                _ => {}
            }
        }
    }

    /// Space scrolls down (smart mode follows the reading order); Shift
    /// backtracks. Faithful port of event.py.
    fn space_key(&mut self, back: bool) {
        let area = self.last_area_px;
        let mut x_step = (area.x * 0.9).floor();
        let y_step = (area.y * 0.9).floor();
        if self.is_manga_mode {
            x_step = -x_step;
        }
        let best = self.zoom_mode == ZOOM_MODE_BEST;
        if back {
            if self.prefs.smart_space_scroll {
                if self.displayed_double() {
                    if self.is_on_first_page() {
                        if !self.scroll(-x_step, 0.0, Some(HBound::First)) {
                            if !self.scroll(0.0, -y_step, None) {
                                self.previous_page();
                            } else {
                                self.scroll_to_fixed(Some(Fixed::EndFirst), None);
                            }
                        }
                    } else if !self.scroll(-x_step, 0.0, Some(HBound::Second)) {
                        if !self.scroll(0.0, -y_step, None) {
                            if !self.scroll_to_fixed(Some(Fixed::EndFirst), None) {
                                self.previous_page();
                            } else {
                                self.scroll_to_fixed(None, Some(Fixed::Bottom));
                            }
                        } else {
                            self.scroll_to_fixed(Some(Fixed::EndSecond), None);
                        }
                    }
                } else if !self.scroll(-x_step, 0.0, None) {
                    if !self.scroll(0.0, -y_step, None) {
                        self.previous_page();
                    } else {
                        self.scroll_to_fixed(Some(Fixed::EndFirst), None);
                    }
                }
            } else if best || !self.scroll(0.0, -y_step, None) {
                self.previous_page();
            }
        } else if self.prefs.smart_space_scroll {
            if self.displayed_double() {
                if self.is_on_first_page() {
                    if !self.scroll(x_step, 0.0, Some(HBound::First)) {
                        if !self.scroll(0.0, y_step, None) {
                            if !self.scroll_to_fixed(Some(Fixed::StartSecond), None) {
                                self.next_page();
                            } else {
                                self.scroll_to_fixed(None, Some(Fixed::Top));
                            }
                        } else {
                            self.scroll_to_fixed(Some(Fixed::StartFirst), None);
                        }
                    }
                } else if !self.scroll(x_step, 0.0, Some(HBound::Second)) {
                    if !self.scroll(0.0, y_step, None) {
                        self.next_page();
                    } else {
                        self.scroll_to_fixed(Some(Fixed::StartSecond), None);
                    }
                }
            } else if !self.scroll(x_step, 0.0, None) {
                if !self.scroll(0.0, y_step, None) {
                    self.next_page();
                } else {
                    self.scroll_to_fixed(Some(Fixed::StartFirst), None);
                }
            }
        } else if best || !self.scroll(0.0, y_step, None) {
            self.next_page();
        }
    }

    fn scroll_with_flipping(&mut self, x: f32, y: f32) {
        if self.scroll(x, y, None) || !self.prefs.flip_with_wheel {
            self.extra_scroll_events = 0;
            return;
        }
        let forwards = y > 0.0 || (self.is_manga_mode && x < 0.0) || (!self.is_manga_mode && x > 0.0);
        if forwards {
            self.extra_scroll_events = (self.extra_scroll_events + 1).max(1);
            if self.extra_scroll_events >= 3 {
                self.extra_scroll_events = 0;
                self.next_page();
            }
        } else {
            self.extra_scroll_events = (self.extra_scroll_events - 1).min(-1);
            if self.extra_scroll_events <= -3 {
                self.extra_scroll_events = 0;
                self.previous_page();
            }
        }
    }

    // ------------------------------------------------------------------
    // Scrolling (in physical pixels, like the GTK adjustments)
    // ------------------------------------------------------------------

    fn box_size(&self) -> Vec2 {
        if self.right_tex.is_some() {
            vec2(self.left_size.x + 2.0 + self.right_size.x, self.left_size.y.max(self.right_size.y))
        } else {
            self.left_size
        }
    }

    fn h_upper(&self) -> f32 {
        (self.box_size().x - self.last_area_px.x).max(0.0)
    }

    fn v_upper(&self) -> f32 {
        (self.box_size().y - self.last_area_px.y).max(0.0)
    }

    /// Scroll x px horizontally and y px vertically. Returns true if the
    /// adjustment values changed.
    pub fn scroll(&mut self, x: f32, y: f32, bound: Option<HBound>) -> bool {
        let (oh, ov) = (self.hval, self.vval);
        let mut hu = self.h_upper();
        let vu = self.v_upper();
        let mut hl = 0.0;
        let mut bound = bound;
        if bound.is_some() && self.is_manga_mode {
            bound = bound.map(|b| if b == HBound::First { HBound::Second } else { HBound::First });
        }
        match bound {
            Some(HBound::First) => hu = (hu - self.right_size.x - 2.0).max(0.0),
            Some(HBound::Second) => hl = self.left_size.x + 2.0,
            None => {}
        }
        let nh = (oh + x).max(hl).min(hu);
        let nv = (ov + y).max(0.0).min(vu);
        self.hval = nh.max(0.0);
        self.vval = nv;
        (ov - self.vval).abs() > 0.01 || (oh - self.hval).abs() > 0.01
    }

    pub fn scroll_to_fixed(&mut self, horiz: Option<Fixed>, vert: Option<Fixed>) -> bool {
        let (oh, ov) = (self.hval, self.vval);
        let mut nh = oh;
        let mut nv = ov;
        let vu = self.v_upper();
        let hu = self.h_upper();
        match vert {
            Some(Fixed::Top) => nv = 0.0,
            Some(Fixed::Middle) => nv = vu / 2.0,
            Some(Fixed::Bottom) => nv = vu,
            _ => {}
        }
        let dd = self.right_tex.is_some();
        let mut horiz = horiz;
        if !dd {
            horiz = horiz.map(|h| match h {
                Fixed::StartSecond | Fixed::EndSecond => Fixed::EndFirst,
                o => o,
            });
        }
        if self.is_manga_mode {
            horiz = horiz.map(|h| {
                if dd {
                    match h {
                        Fixed::StartFirst => Fixed::EndSecond,
                        Fixed::EndFirst => Fixed::StartSecond,
                        Fixed::StartSecond => Fixed::EndFirst,
                        Fixed::EndSecond => Fixed::StartFirst,
                        o => o,
                    }
                } else {
                    match h {
                        Fixed::StartFirst => Fixed::EndFirst,
                        Fixed::EndFirst => Fixed::StartFirst,
                        o => o,
                    }
                }
            });
        }
        match horiz {
            Some(Fixed::Left) | Some(Fixed::StartFirst) => nh = 0.0,
            Some(Fixed::Middle) => nh = hu / 2.0,
            Some(Fixed::Right) | Some(Fixed::EndSecond) => nh = hu,
            Some(Fixed::EndFirst) => {
                nh = if dd { self.left_size.x - self.last_area_px.x } else { hu };
            }
            Some(Fixed::StartSecond) => nh = self.left_size.x + 2.0,
            _ => {}
        }
        self.hval = nh.max(0.0).min(hu);
        self.vval = nv.max(0.0).min(vu);
        (ov - self.vval).abs() > 0.01 || (oh - self.hval).abs() > 0.01
    }

    fn is_on_first_page(&self) -> bool {
        if !self.displayed_double() {
            return true;
        }
        let w = self.last_area_px.x;
        let upper = self.box_size().x.max(w);
        if self.is_manga_mode {
            self.hval >= upper - w || self.hval > self.left_size.x
        } else {
            self.hval == 0.0 || self.hval + w <= self.left_size.x
        }
    }

    // ------------------------------------------------------------------
    // Rendering of the page(s)  (_draw_image)
    // ------------------------------------------------------------------

    fn render(&mut self, ctx: &Context, area_px: Vec2) {
        let max_side = ctx.input(|i| i.max_texture_side).max(2048) as i64;
        let aw = area_px.x.max(1.0) as i64;
        let ah = area_px.y.max(1.0) as i64;
        let mut sw: i64 = if self.zoom_mode == ZOOM_MODE_HEIGHT { -1 } else { aw };
        let mut sh: i64 = if self.zoom_mode == ZOOM_MODE_WIDTH { -1 } else { ah };
        let mut scale_up = self.prefs.stretch;
        self.is_virtual_double_page = self.fh.get_virtual_double_page(self.is_double_page, &self.prefs);
        let checkered = self.prefs.checkered_bg_for_transparent_images;
        let rot_of = |d: &imageops::Decoded, p: &Prefs| {
            let mut r = p.rotation;
            if p.auto_rotate_from_exif {
                r = (r + d.implied_rotation) % 360;
            }
            r
        };
        let finish = |mut img: RgbaImage, p: &Prefs, e: &Enhance, alpha: bool| {
            if p.horizontal_flip {
                img = imageops::flip(img, true);
            }
            if p.vertical_flip {
                img = imageops::flip(img, false);
            }
            if !e.is_identity() {
                imageops::enhance(&mut img, e, alpha);
            }
            img
        };
        let cur = self.fh.get_current_page();
        if self.displayed_double() {
            let mut l = self.fh.get_page(cur);
            let mut r = self.fh.get_page(cur + 1);
            if self.is_manga_mode {
                std::mem::swap(&mut l, &mut r);
            }
            let lrot = rot_of(&l, &self.prefs);
            let rrot = rot_of(&r, &self.prefs);
            let ldim = (l.img.width(), l.img.height());
            let rdim = (r.img.width(), r.img.height());
            if self.zoom_mode == ZOOM_MODE_MANUAL {
                let rd = |d: (u32, u32), rot: u32| if rot == 90 || rot == 270 { (d.1, d.0) } else { d };
                let (lw, lh) = rd(ldim, lrot);
                let (rw, rh) = rd(rdim, rrot);
                sw = (self.manual_zoom * (lw + rw) as f64 / 100.0) as i64;
                sh = (self.manual_zoom * lh.max(rh) as f64 / 100.0) as i64;
                sw = sw.min(max_side * 2);
                sh = sh.min(max_side);
                scale_up = true;
            }
            let (b1, b2) = imageops::fit_2_boxes(ldim, rdim, sw, sh, lrot, rrot);
            let s1 = imageops::fit_in_rectangle_size(ldim.0, ldim.1, b1.0, b1.1, scale_up, lrot);
            let s2 = imageops::fit_in_rectangle_size(rdim.0, rdim.1, b2.0, b2.1, scale_up, rrot);
            let li = finish(imageops::scale_for_display(&l, s1.0, s1.1, lrot, checkered), &self.prefs, &self.enhancer, l.has_alpha);
            let ri = finish(imageops::scale_for_display(&r, s2.0, s2.1, rrot, checkered), &self.prefs, &self.enhancer, r.has_alpha);
            let lp = 100.0 * s1.0 as f64 / ldim.0.max(1) as f64;
            let rp = 100.0 * s2.0 as f64 / rdim.0.max(1) as f64;
            self.page_info = format!("{},{} / {}", cur, cur + 1, self.fh.get_number_of_pages());
            self.resolution = format!("{}x{} ({:.1}%), {}x{} ({:.1}%)", ldim.0, ldim.1, lp, rdim.0, rdim.1, rp);
            self.left_size = vec2(li.width() as f32, li.height() as f32);
            self.right_size = vec2(ri.width() as f32, ri.height() as f32);
            self.left_tex = Some(upload(ctx, "page-left", &li));
            self.right_tex = Some(upload(ctx, "page-right", &ri));
            self.left_image = Some(li);
        } else {
            let d = self.fh.get_page(cur);
            let rot = rot_of(&d, &self.prefs);
            let (ux, uy) = (d.img.width(), d.img.height());
            if self.zoom_mode == ZOOM_MODE_MANUAL {
                sw = (self.manual_zoom * ux as f64 / 100.0) as i64;
                sh = (self.manual_zoom * uy as f64 / 100.0) as i64;
                if rot == 90 || rot == 270 {
                    std::mem::swap(&mut sw, &mut sh);
                }
                sw = sw.min(max_side);
                sh = sh.min(max_side);
                scale_up = true;
            }
            let s = imageops::fit_in_rectangle_size(ux, uy, sw, sh, scale_up, rot);
            let img = finish(imageops::scale_for_display(&d, s.0, s.1, rot, checkered), &self.prefs, &self.enhancer, d.has_alpha);
            let pct = 100.0 * s.0 as f64 / ux.max(1) as f64;
            self.page_info = format!("{} / {}", cur, self.fh.get_number_of_pages());
            self.resolution = format!("{}x{} ({:.1}%)", ux, uy, pct);
            self.left_size = vec2(img.width() as f32, img.height() as f32);
            self.right_size = Vec2::ZERO;
            self.left_tex = Some(upload(ctx, "page-left", &img));
            self.right_tex = None;
            self.left_image = Some(img);
        }
        self.refresh_bg();
        self.status_filename = self.fh.get_pretty_current_filename();
        self.status_message = None;
        self.lens_key = None;
        self.dialogs.histogram_dirty = true;
    }

    // ------------------------------------------------------------------
    // Thumbnail sidebar
    // ------------------------------------------------------------------

    /// Background colour according to the preferences and the current page.
    pub fn refresh_bg(&mut self) {
        self.bg_colour = match &self.left_image {
            Some(li) if self.prefs.smart_bg => imageops::most_common_edge_colour(li),
            _ => self.prefs.bg_rgb8(),
        };
    }

    pub fn thumbbar_clear(&mut self) {
        self.thumbbar.cancel.fetch_add(1, Ordering::SeqCst);
        self.thumbbar.thumbs.clear();
        self.thumbbar.loaded_gen = None;
        self.thumbbar.rx = None;
        self.thumbbar.scroll = 0.0;
    }

    fn thumbbar_width(&self) -> f32 {
        self.prefs.thumbnail_size as f32 + 7.0 + gtk::SCROLLBAR_W
    }

    fn thumbbar_load(&mut self, ctx: &Context) {
        if !self.fh.file_loaded || self.thumbbar.loaded_gen == Some(self.fh.generation) {
            return;
        }
        let gen_token = self.thumbbar.cancel.fetch_add(1, Ordering::SeqCst) + 1;
        self.thumbbar.loaded_gen = Some(self.fh.generation);
        let n = self.fh.get_number_of_pages();
        self.thumbbar.thumbs = (0..n).map(|_| Thumb { tex: None }).collect();
        let (tx, rx) = crossbeam_channel::unbounded();
        self.thumbbar.rx = Some(rx);
        let source = self.fh.source();
        let cancel = self.thumbbar.cancel.clone();
        let size = self.prefs.thumbnail_size;
        let numbers = self.prefs.show_page_numbers_on_thumbnails;
        let create = self.prefs.create_thumbnails && self.fh.archive_type.is_none();
        let ctx = ctx.clone();
        let _ = std::thread::Builder::new().name("comix-thumbs".into()).spawn(move || {
            for i in 0..n {
                if cancel.load(Ordering::SeqCst) != gen_token {
                    return;
                }
                let thumb = match &source.entries[i] {
                    Entry::Disk(p) if size <= 128 => crate::thumbnail::get_thumbnail(p, create, &crate::thumbnail::default_thumbdir()),
                    e => source.bytes(e).and_then(|b| imageops::decode(&b)).map(|d| imageops::make_thumbnail(&d, size, size, 0)),
                };
                let thumb = thumb.unwrap_or_else(|| crate::filehandler::missing_image().img);
                let d = imageops::Decoded { has_alpha: false, implied_rotation: 0, format_name: String::new(), img: thumb };
                let (tw, th) = imageops::fit_in_rectangle_size(d.img.width(), d.img.height(), size as i64, size as i64, false, 0);
                let mut t = if (tw, th) != d.img.dimensions() { imageops::resize(&d.img, tw, th) } else { d.img };
                if numbers {
                    imageops::add_page_number(&mut t, i + 1);
                }
                let t = imageops::add_border(&t, 1, [0, 0, 0, 255]);
                let ci = ColorImage::from_rgba_unmultiplied([t.width() as usize, t.height() as usize], t.as_raw());
                if tx.send((gen_token, i, ci)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
    }

    fn thumbbar_receive(&mut self, ctx: &Context) {
        let cur = self.thumbbar.cancel.load(Ordering::SeqCst);
        if let Some(rx) = &self.thumbbar.rx {
            let mut got = 0;
            while let Ok((g, i, ci)) = rx.try_recv() {
                if g != cur {
                    continue;
                }
                if let Some(t) = self.thumbbar.thumbs.get_mut(i) {
                    t.tex = Some(ctx.load_texture(format!("thumb-{}", i), ci, TextureOptions::LINEAR));
                }
                got += 1;
                if got > 64 {
                    ctx.request_repaint();
                    break;
                }
            }
        }
    }

    fn thumb_row_h(&self, i: usize, ppp: f32) -> f32 {
        let default = self.prefs.thumbnail_size as f32 + 2.0;
        let h = self.thumbbar.thumbs.get(i).and_then(|t| t.tex.as_ref()).map(|t| t.resolution()[1] as f32).unwrap_or(default);
        h / ppp + 6.0
    }

    fn draw_thumbbar(&mut self, ui: &mut Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point();
        self.thumbbar_load(&ctx);
        self.thumbbar_receive(&ctx);
        let list = Rect::from_min_max(rect.min, pos2(rect.right() - gtk::SCROLLBAR_W, rect.bottom()));
        let sb = Rect::from_min_max(pos2(list.right(), rect.top()), rect.max);
        let p = ui.painter_at(list);
        gtk::fill(&p, list, gtk::BASE);
        let n = self.thumbbar.thumbs.len();
        let heights: Vec<f32> = (0..n).map(|i| self.thumb_row_h(i, ppp)).collect();
        let total: f32 = heights.iter().sum();
        let sel = self.fh.current_index();
        if self.thumbbar.want_select_scroll && n > 0 {
            self.thumbbar.want_select_scroll = false;
            let y: f32 = heights[..sel.min(n)].iter().sum();
            let h = heights.get(sel).copied().unwrap_or(0.0);
            if y < self.thumbbar.scroll || y + h > self.thumbbar.scroll + list.height() {
                self.thumbbar.scroll = y + h / 2.0 - list.height() / 2.0;
            }
        }
        // Wheel over the sidebar scrolls 60 px per step.
        let resp = ui.interact(list, Id::unique("thumbbar"), Sense::click());
        if resp.hovered() {
            let steps = wheel_steps(&ctx);
            self.thumbbar.scroll -= steps.y * 60.0;
        }
        self.thumbbar.scroll = self.thumbbar.scroll.clamp(0.0, (total - list.height()).max(0.0));
        let mut y = list.top() - self.thumbbar.scroll;
        let mut clicked: Option<usize> = None;
        let click_pos = if resp.clicked() { resp.interact_pointer_pos() } else { None };
        for (i, h) in heights.iter().enumerate() {
            let row = Rect::from_min_size(pos2(list.left(), y), vec2(list.width(), *h));
            y += h;
            if row.bottom() < list.top() || row.top() > list.bottom() {
                continue;
            }
            let selected = i == sel || (self.displayed_double() && i == sel + 1);
            if selected {
                gtk::grad_rect(&p, row, 0.0, shade(gtk::SEL_BG, 1.04), shade(gtk::SEL_BG, 0.94));
            }
            if let Some(t) = self.thumbbar.thumbs[i].tex.as_ref() {
                let sz = vec2(t.resolution()[0] as f32, t.resolution()[1] as f32) / ppp;
                let r = Rect::from_center_size(row.center(), sz);
                let r = Rect::from_min_size(snap(r.min, ppp), sz);
                p.image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            if let Some(cp) = click_pos {
                if row.contains(cp) {
                    clicked = Some(i);
                }
            }
        }
        let mut sv = self.thumbbar.scroll;
        gtk::scrollbar(ui, Id::unique("thumbbar-sb"), sb, true, &mut sv, total.max(list.height()), list.height(), 15.0);
        self.thumbbar.scroll = sv;
        if let Some(i) = clicked {
            self.set_page(i + 1);
        }
    }

    // ------------------------------------------------------------------
    // Magnifying glass (lens.py)
    // ------------------------------------------------------------------

    fn lens_image(&self, x: f32, y: f32) -> Option<RgbaImage> {
        if !self.fh.file_loaded {
            return None;
        }
        let size = self.prefs.lens_size;
        let mut canvas = RgbaImage::from_pixel(size, size, image::Rgba([0, 0, 0, 0xbb]));
        let area = self.last_area_px;
        if self.right_tex.is_some() {
            let cur = self.fh.get_current_page();
            let (mut l, mut r) = (self.fh.get_page(cur), self.fh.get_page(cur + 1));
            if self.is_manga_mode {
                std::mem::swap(&mut l, &mut r);
            }
            self.lens_add(&mut canvas, x, y, self.left_size, &l, self.right_size.x, true, area);
            self.lens_add(&mut canvas, x, y, self.right_size, &r, self.left_size.x, false, area);
        } else {
            let d = self.fh.get_page(self.fh.get_current_page());
            self.lens_add(&mut canvas, x, y, self.left_size, &d, 0.0, true, area);
        }
        Some(imageops::add_border(&canvas, 1, [0, 0, 0, 255]))
    }

    #[allow(clippy::too_many_arguments)]
    fn lens_add(&self, canvas: &mut RgbaImage, x: f32, y: f32, image_size: Vec2, src: &imageops::Decoded, other_w: f32, left: bool, area: Vec2) {
        let pad_x = if left {
            ((area.x - other_w - image_size.x) / 2.0).floor().max(0.0)
        } else {
            ((area.x - other_w - image_size.x) / 2.0).floor().max(0.0) + other_w + 2.0
        };
        let pad_y = ((area.y - image_size.y) / 2.0).floor().max(0.0);
        let (mut x, mut y) = ((x - pad_x) as f64, (y - pad_y) as f64);
        let mut rotation = self.prefs.rotation;
        if self.prefs.auto_rotate_from_exif {
            rotation = (rotation + src.implied_rotation) % 360;
        }
        let (sw, sh) = (src.img.width() as f64, src.img.height() as f64);
        let scale = if rotation == 90 || rotation == 270 { sh / image_size.x.max(1.0) as f64 } else { sw / image_size.x.max(1.0) as f64 };
        x *= scale;
        y *= scale;
        let source_mag = self.prefs.lens_magnification as f64 / scale;
        let mut width = self.prefs.lens_size as f64 / source_mag;
        let mut height = width;
        let paste_left = x > width / 2.0;
        let paste_top = y > height / 2.0;
        let mut dest_x = (((width / 2.0 - x) * source_mag).ceil()).max(0.0) as i64;
        let mut dest_y = (((height / 2.0 - y) * source_mag).ceil()).max(0.0) as i64;
        match rotation {
            90 => {
                let nx = y;
                y = sh - x;
                x = nx;
            }
            180 => {
                x = sw - x;
                y = sh - y;
            }
            270 => {
                let nx = sw - y;
                y = x;
                x = nx;
            }
            _ => {}
        }
        if self.prefs.horizontal_flip {
            if rotation == 90 || rotation == 270 { y = sh - y } else { x = sw - x }
        }
        if self.prefs.vertical_flip {
            if rotation == 90 || rotation == 270 { x = sw - x } else { y = sh - y }
        }
        let mut src_x = x - width / 2.0;
        let mut src_y = y - height / 2.0;
        if src_x < 0.0 {
            width += src_x;
            src_x = 0.0;
        }
        if src_y < 0.0 {
            height += src_y;
            src_y = 0.0;
        }
        width = width.min(sw - src_x).max(0.0);
        height = height.min(sh - src_y).max(0.0);
        if width < 1.0 || height < 1.0 {
            return;
        }
        let sub = image::imageops::crop_imm(&src.img, src_x as u32, src_y as u32, width as u32, height as u32).to_image();
        let nw = (source_mag * sub.width() as f64).ceil().max(1.0) as u32;
        let nh = (source_mag * sub.height() as f64).ceil().max(1.0) as u32;
        let nw = nw.min(4096);
        let nh = nh.min(4096);
        let mut sub = imageops::resize(&sub, nw, nh);
        if src.has_alpha {
            imageops::composite_background(&mut sub, self.prefs.checkered_bg_for_transparent_images);
        }
        let mut sub = imageops::rotate(sub, rotation);
        if self.prefs.horizontal_flip {
            sub = imageops::flip(sub, true);
        }
        if self.prefs.vertical_flip {
            sub = imageops::flip(sub, false);
        }
        if paste_left {
            dest_x = 0;
        } else {
            dest_x = dest_x.min(canvas.width() as i64 - sub.width() as i64);
        }
        if paste_top {
            dest_y = 0;
        } else {
            dest_y = dest_y.min(canvas.height() as i64 - sub.height() as i64);
        }
        image::imageops::replace(canvas, &sub, dest_x, dest_y);
    }

    // ------------------------------------------------------------------
    // Frame
    // ------------------------------------------------------------------

    fn draw_menubar(&mut self, ui: &mut Ui, rect: Rect) -> Rect {
        let p = ui.painter().clone();
        gtk::grad_rect(&p, rect, 0.0, shade(BG, 1.02), shade(BG, 0.94));
        gtk::hline(&p, rect.left(), rect.right(), rect.bottom() - 1.0, shade(BG, 0.75));
        let titles = self.menu_titles();
        let mut x = rect.left() + 2.0;
        let any_open = matches!(self.open_menu, Some(OpenMenu::Bar(_)));
        for (i, t) in titles.iter().enumerate() {
            let w = gtk::text_width(ui, t, gtk::font()) + 16.0;
            let r = Rect::from_min_size(pos2(x, rect.top() + 1.0), vec2(w, rect.height() - 3.0));
            x += w;
            let resp = ui.interact(r, Id::unique(("menubar", i)), Sense::click());
            let is_open = self.open_menu == Some(OpenMenu::Bar(i));
            if resp.clicked() {
                if is_open {
                    self.open_menu = None;
                } else {
                    self.open_menu = Some(OpenMenu::Bar(i));
                    self.popup_state = PopupState::default();
                }
            } else if any_open && resp.hovered() && !is_open {
                self.open_menu = Some(OpenMenu::Bar(i));
                self.popup_state = PopupState::default();
            }
            let is_open = self.open_menu == Some(OpenMenu::Bar(i));
            if is_open {
                gtk::selected_bg(&p, r, 2.0);
            }
            p.text(r.center(), Align2::CENTER_CENTER, t, gtk::font(), if is_open { gtk::SEL_FG } else { FG });
        }
        rect
    }

    fn menubar_item_x(&self, ui: &Ui, idx: usize, rect: Rect) -> f32 {
        let titles = self.menu_titles();
        let mut x = rect.left() + 2.0;
        for t in titles.iter().take(idx) {
            x += gtk::text_width(ui, t, gtk::font()) + 16.0;
        }
        x
    }

    fn draw_toolbar(&mut self, ui: &mut Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        gtk::grad_rect(&p, rect, 0.0, shade(BG, 1.0), shade(BG, 0.93));
        gtk::hline(&p, rect.left(), rect.right(), rect.bottom() - 1.0, shade(BG, 0.75));
        let bw = 34.0;
        let bh = 32.0;
        let y = rect.center().y - bh / 2.0;
        let nav = [
            (Act::FirstPage, "go-first-22", "First page"),
            (Act::PreviousPage, "go-previous-22", "Previous page"),
            (Act::NextPage, "go-next-22", "Next page"),
            (Act::LastPage, "go-last-22", "Last page"),
        ];
        let mut x = rect.left() + 4.0;
        let mut acts: Vec<Act> = Vec::new();
        for (act, icon, tip) in nav {
            let r = Rect::from_min_size(pos2(x, y), vec2(bw, bh));
            x += bw;
            if self.tool_button(ui, r, act, icon, tip, false, 22.0) {
                acts.push(act);
            }
        }
        let right = [
            (Some(Act::BestFit), "comix-fitbest", "Best fit mode", self.zoom_mode == ZOOM_MODE_BEST),
            (Some(Act::FitWidth), "comix-fitwidth", "Fit width mode", self.zoom_mode == ZOOM_MODE_WIDTH),
            (Some(Act::FitHeight), "comix-fitheight", "Fit height mode", self.zoom_mode == ZOOM_MODE_HEIGHT),
            (Some(Act::FitManual), "comix-fitmanual", "Manual zoom mode", self.zoom_mode == ZOOM_MODE_MANUAL),
            (None, "", "", false),
            (Some(Act::DoublePage), "comix-double-page", "Double page mode", self.is_double_page),
            (Some(Act::MangaMode), "comix-manga", "Manga mode", self.is_manga_mode),
            (None, "", "", false),
            (Some(Act::Lens), "comix-lens", "Magnifying glass", self.lens_active),
        ];
        let total: f32 = right.iter().map(|r| if r.0.is_some() { bw } else { 10.0 }).sum();
        let mut x = rect.right() - 4.0 - total;
        for (act, icon, tip, active) in right {
            match act {
                Some(a) => {
                    let r = Rect::from_min_size(pos2(x, y), vec2(bw, bh));
                    if self.tool_button(ui, r, a, icon, tip, active, 24.0) {
                        acts.push(a);
                    }
                    x += bw;
                }
                None => {
                    gtk::vsep(&p, x + 4.0, rect.top() + 6.0, rect.bottom() - 6.0);
                    x += 10.0;
                }
            }
        }
        for a in acts {
            self.activate(&ctx, a);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn tool_button(&self, ui: &mut Ui, r: Rect, act: Act, icon: &str, tip: &str, active: bool, isz: f32) -> bool {
        let sens = self.sensitive(act);
        let resp = ui.interact(r, Id::unique(("tool", icon)), if sens { Sense::click() } else { Sense::hover() });
        let p = ui.painter();
        if sens && (resp.hovered() || active || resp.is_pointer_button_down_on()) {
            let st = gtk::BtnState {
                hover: resp.hovered(),
                pressed: resp.is_pointer_button_down_on(),
                active,
                sensitive: true,
                focus: false,
            };
            gtk::button_bg(p, r, st, 3.0);
        }
        if let Some(t) = self.icons.get(icon) {
            let off = if resp.is_pointer_button_down_on() || active { vec2(1.0, 1.0) } else { Vec2::ZERO };
            let ir = Rect::from_center_size(r.center() + off, vec2(isz, isz));
            let tint = if sens { Color32::WHITE } else { Color32::from_white_alpha(90) };
            p.image(t.id(), ir, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
        }
        let clicked = sens && resp.clicked();
        resp.on_hover_text(tr(tip));
        clicked
    }

    fn draw_statusbar(&self, ui: &mut Ui, rect: Rect) {
        let p = ui.painter();
        gtk::fill(p, rect, BG);
        gtk::hline(p, rect.left(), rect.right(), rect.top(), Color32::WHITE);
        let text = match &self.status_message {
            Some(m) => format!(" {}", m),
            None if self.fh.file_loaded => format!(" {}      |      {}      |      {}", self.page_info, self.resolution, self.status_filename),
            None => String::new(),
        };
        let clip = p.with_clip_rect(rect.shrink2(vec2(2.0, 0.0)));
        clip.text(pos2(rect.left() + 2.0, rect.center().y), Align2::LEFT_CENTER, text, gtk::font(), FG);
        if !self.is_fullscreen {
            gtk::resize_grip(p, rect);
        }
    }

    fn main_area(&mut self, ui: &mut Ui, area: Rect, hscroll: Option<Rect>, vscroll: Option<Rect>) {
        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point();
        let area_px = area.size() * ppp;
        let area_px = vec2(area_px.x.floor(), area_px.y.floor());
        if (area_px - self.last_area_px).length() > 0.5 {
            self.last_area_px = area_px;
            self.draw_image(false, false);
        }
        if let Some((at_bottom, scroll)) = self.redraw.take() {
            if self.fh.file_loaded {
                self.render(&ctx, area_px);
                self.hval = self.hval.min(self.h_upper());
                self.vval = self.vval.min(self.v_upper());
                if scroll {
                    if at_bottom {
                        self.scroll_to_fixed(Some(Fixed::EndSecond), Some(Fixed::Bottom));
                    } else {
                        self.scroll_to_fixed(Some(Fixed::StartFirst), Some(Fixed::Top));
                    }
                }
                let dd = self.displayed_double();
                self.fh.do_cacheing(self.is_double_page, dd, &self.prefs);
            }
        }
        let [r, g, b] = self.bg_colour;
        let p = ui.painter_at(area);
        gtk::fill(&p, area, Color32::from_rgb(r, g, b));
        let bx = self.box_size();
        let pad_x = ((area_px.x - bx.x) / 2.0).floor().max(0.0);
        let pad_y = ((area_px.y - bx.y) / 2.0).floor().max(0.0);
        let origin_px = vec2(pad_x - self.hval, pad_y - self.vval);
        let to_pt = |v: Vec2| v / ppp;
        let base = snap(area.min, ppp);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        if let Some(t) = &self.left_tex {
            let r = Rect::from_min_size(base + to_pt(origin_px.round()), to_pt(self.left_size));
            p.image(t.id(), r, uv, Color32::WHITE);
        }
        if let Some(t) = &self.right_tex {
            let off = origin_px + vec2(self.left_size.x + 2.0, 0.0);
            let r = Rect::from_min_size(base + to_pt(off.round()), to_pt(self.right_size));
            p.image(t.id(), r, uv, Color32::WHITE);
        }

        // Scrollbars
        if let Some(sr) = vscroll {
            let mut v = self.vval;
            if gtk::scrollbar(ui, Id::unique("main-vscroll"), sr, true, &mut v, bx.y.max(area_px.y), area_px.y, 15.0 * ppp) {
                self.vval = v;
            }
            self.vval = self.vval.min(self.v_upper());
        }
        if let Some(sr) = hscroll {
            let mut v = self.hval;
            if gtk::scrollbar(ui, Id::unique("main-hscroll"), sr, false, &mut v, bx.x.max(area_px.x), area_px.x, 15.0 * ppp) {
                self.hval = v;
            }
            self.hval = self.hval.min(self.h_upper());
        }

        // Mouse
        let resp = ui.interact(area, Id::unique("main-area"), Sense::click_and_drag());
        let menu_open = self.open_menu.is_some();
        if !menu_open {
            if resp.drag_started_by(egui::PointerButton::Primary) {
                self.drag_moved = false;
            }
            if resp.dragged_by(egui::PointerButton::Primary) {
                let d = resp.drag_delta() * ppp;
                if d != Vec2::ZERO {
                    self.drag_moved = true;
                    self.scroll(-d.x, -d.y, None);
                }
                ctx.set_cursor_icon(CursorIcon::Move);
            }
            if resp.clicked_by(egui::PointerButton::Primary) {
                self.next_page();
            }
            if resp.secondary_clicked() {
                let pos = resp.interact_pointer_pos().unwrap_or(area.center());
                self.open_menu = Some(OpenMenu::Context(pos));
                self.popup_state = PopupState::default();
            }
            let middle_down = ctx.input(|i| i.pointer.button_down(egui::PointerButton::Middle));
            if resp.hovered() && ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Middle)) {
                self.dialogs.lens_by_middle = true;
                self.lens_active = true;
            }
            if self.dialogs.lens_by_middle && !middle_down {
                self.dialogs.lens_by_middle = false;
                self.lens_active = false;
            }
            if resp.hovered() {
                let steps = wheel_steps(&ctx);
                self.wheel(steps, middle_down);
            }
        }
        // Lens
        if self.lens_active && self.fh.file_loaded {
            if let Some(pos) = ctx.pointer_hover_pos().filter(|p| area.contains(*p)) {
                let lx = (pos.x - area.left()) * ppp + self.hval;
                let ly = (pos.y - area.top()) * ppp + self.vval;
                let key = (lx as i32, ly as i32);
                if self.lens_key != Some(key) {
                    // Layout coordinates (get_layout_pointer_position).
                    if let Some(img) = self.lens_image(lx, ly) {
                        self.lens_tex = Some(upload(&ctx, "lens", &img));
                    }
                    self.lens_key = Some(key);
                }
                if let Some(t) = &self.lens_tex {
                    let sz = vec2(t.resolution()[0] as f32, t.resolution()[1] as f32) / ppp;
                    let r = Rect::from_center_size(pos, sz);
                    let fp = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("lens-layer")));
                    fp.image(t.id(), Rect::from_min_size(snap(r.min, ppp), sz), uv, Color32::WHITE);
                }
                ctx.set_cursor_icon(CursorIcon::None);
            }
        } else if self.is_fullscreen && resp.hovered() && self.last_pointer_move.elapsed() > Duration::from_secs(2) && !resp.dragged() {
            ctx.set_cursor_icon(CursorIcon::None);
        }
        self.dialogs.main_area_rect = Some(area);
    }

    fn wheel(&mut self, steps: Vec2, middle_down: bool) {
        if middle_down {
            return;
        }
        let best = self.zoom_mode == ZOOM_MODE_BEST;
        let mut n = steps.y;
        while n.abs() >= 1.0 {
            let up = n > 0.0;
            n -= n.signum();
            if best {
                if up { self.previous_page() } else { self.next_page() }
            } else if self.zoom_mode == ZOOM_MODE_HEIGHT {
                let dx = if up { -70.0 } else { 70.0 };
                self.scroll_with_flipping(if self.is_manga_mode { -dx } else { dx }, 0.0);
            } else {
                self.scroll_with_flipping(0.0, if up { -70.0 } else { 70.0 });
            }
        }
        let mut h = steps.x;
        while h.abs() >= 1.0 {
            // Content moving left (negative) = scrolling right = next page.
            if h < 0.0 { self.next_page() } else { self.previous_page() }
            h -= h.signum();
        }
    }

    fn frame_logic(&mut self, ctx: &Context) {
        if !self.started {
            self.started = true;
            if let Some((p, page)) = self.pending_open.take() {
                self.open_file(&p, page);
            }
            if self.show_library_on_start {
                self.open_library();
            }
        }
        // Dropped files open the first one.
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if let Some(p) = dropped.into_iter().next() {
            if !self.library.as_ref().map(|l| l.hovered_drop).unwrap_or(false) {
                self.open_file(&p, 1);
            }
        }
        // Pointer movement (cursor auto-hide in fullscreen).
        let pos = ctx.pointer_latest_pos();
        if pos != self.last_pointer_pos {
            self.last_pointer_pos = pos;
            self.last_pointer_move = Instant::now();
        }
        if self.is_fullscreen {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        // Slideshow
        if self.slideshow_running {
            if !self.fh.file_loaded {
                self.slideshow_running = false;
            } else if Instant::now() >= self.slideshow_next {
                if self.fh.is_last_page(self.displayed_double()) {
                    self.slideshow_running = false;
                } else {
                    self.next_page();
                    self.slideshow_next = Instant::now() + Duration::from_millis(self.prefs.slideshow_delay as u64);
                }
            }
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        // Remember the window geometry (not in fullscreen).
        let info = ctx.input(|i| (i.viewport().inner_rect, i.viewport().outer_rect, i.viewport().fullscreen));
        if let (Some(inner), outer, fs) = info {
            if fs != Some(true) && !self.is_fullscreen {
                self.prefs.window_width = inner.width();
                self.prefs.window_height = inner.height();
                if let Some(o) = outer {
                    self.prefs.window_x = Some(o.left());
                    self.prefs.window_y = Some(o.top());
                }
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            self.quit_requested = true;
        }
    }

    /// Save state on exit (terminate_program).
    pub fn terminate(&mut self) {
        if self.prefs.auto_load_last_file && self.fh.file_loaded {
            self.prefs.path_to_last_file = self.fh.get_real_path().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            self.prefs.page_of_last_file = self.fh.get_current_page();
        } else {
            self.prefs.path_to_last_file.clear();
            self.prefs.page_of_last_file = 1;
        }
        if let Some(l) = &mut self.library {
            l.close(&mut self.prefs);
        }
        self.fh.cleanup();
        crate::archive::cleanup();
        self.prefs.save();
        self.bookmarks.save();
    }

    fn ui_main(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.frame_logic(&ctx);
        let full = ui.max_rect();
        gtk::fill(ui.painter(), full, BG);
        let modal = self.dialogs.is_modal_open() || self.library.as_ref().map(|l| l.modal_open()).unwrap_or(false);
        if modal {
            ui.disable();
        }
        if !modal && self.open_menu.is_none() {
            self.handle_keys(&ctx);
        }
        let hidden = self.bars_hidden();
        let mut top = full.top();
        let mut bottom = full.bottom();
        let mut menubar_rect = None;
        if !hidden && self.prefs.show_menubar {
            let r = Rect::from_min_size(pos2(full.left(), top), vec2(full.width(), MENUBAR_H));
            menubar_rect = Some(self.draw_menubar(ui, r));
            top += MENUBAR_H;
        }
        if !hidden && self.prefs.show_toolbar {
            let r = Rect::from_min_size(pos2(full.left(), top), vec2(full.width(), TOOLBAR_H));
            self.draw_toolbar(ui, r);
            top += TOOLBAR_H;
        }
        if !hidden && self.prefs.show_statusbar {
            let r = Rect::from_min_max(pos2(full.left(), bottom - STATUSBAR_H), pos2(full.right(), bottom));
            self.draw_statusbar(ui, r);
            bottom -= STATUSBAR_H;
        }
        let mut left = full.left();
        if !hidden && self.prefs.show_thumbnails {
            let w = self.thumbbar_width();
            let r = Rect::from_min_max(pos2(left, top), pos2(left + w, bottom));
            self.draw_thumbbar(ui, r);
            left += w;
        } else if hidden || !self.prefs.show_thumbnails {
            // Free memory and stop loading when hidden (like the original).
            if !self.thumbbar.thumbs.is_empty() {
                self.thumbbar_clear();
            }
        }
        let mut right = full.right();
        let (mut vs, mut hs) = (None, None);
        if !hidden && self.prefs.show_scrollbar {
            let want_v = self.zoom_mode == ZOOM_MODE_WIDTH || self.zoom_mode == ZOOM_MODE_MANUAL;
            let want_h = self.zoom_mode == ZOOM_MODE_HEIGHT || self.zoom_mode == ZOOM_MODE_MANUAL;
            if want_h {
                hs = Some(Rect::from_min_max(pos2(left, bottom - gtk::SCROLLBAR_W), pos2(right - if want_v { gtk::SCROLLBAR_W } else { 0.0 }, bottom)));
                bottom -= gtk::SCROLLBAR_W;
            }
            if want_v {
                vs = Some(Rect::from_min_max(pos2(right - gtk::SCROLLBAR_W, top), pos2(right, bottom)));
                right -= gtk::SCROLLBAR_W;
            }
        }
        let area = Rect::from_min_max(pos2(left, top), pos2(right, bottom));
        self.main_area(ui, area, hs, vs);
        self.update_title(&ctx);

        // Popup menus
        if let Some(m) = self.open_menu {
            let (items, pos, ignore) = match m {
                OpenMenu::Bar(i) => {
                    let mr = menubar_rect.unwrap_or(Rect::NOTHING);
                    let x = self.menubar_item_x(ui, i, mr);
                    (self.menu_items(i), pos2(x, mr.bottom() - 1.0), menubar_rect)
                }
                OpenMenu::Context(p) => (self.popup_items(), p, None),
            };
            let mut st = std::mem::take(&mut self.popup_state);
            let res = menu::show_popup(&ctx, Id::unique("main-menu"), pos, &items, &self.icons, &mut st, ignore);
            self.popup_state = st;
            match res {
                MenuResult::Act(a) => {
                    self.open_menu = None;
                    self.activate(&ctx, a);
                }
                MenuResult::Close => self.open_menu = None,
                MenuResult::None => {}
            }
            if menubar_rect.is_none() && matches!(m, OpenMenu::Bar(_)) {
                self.open_menu = None;
            }
        }

        // Secondary windows
        self.show_dialogs(&ctx);
        self.show_library(&ctx);

        if self.quit_requested {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }
}

#[cfg(test)]
#[path = "uitest.rs"]
mod uitest;

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.ui_main(ui);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        BG.to_normalized_gamma_f32()
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.terminate();
    }
}

pub fn upload(ctx: &Context, name: &str, img: &RgbaImage) -> TextureHandle {
    let ci = ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
    ctx.load_texture(name, ci, TextureOptions::LINEAR)
}

/// Snap a point to the physical pixel grid.
pub fn snap(p: Pos2, ppp: f32) -> Pos2 {
    pos2((p.x * ppp).round() / ppp, (p.y * ppp).round() / ppp)
}

/// Discrete wheel steps this frame (+y = wheel up). Pixel-precise devices
/// (touchpads) accumulate 50 px per step.
pub fn wheel_steps(ctx: &Context) -> Vec2 {
    let acc_id = Id::unique("wheel-acc");
    let mut acc: Vec2 = ctx.data(|d| d.get_temp(acc_id)).unwrap_or(Vec2::ZERO);
    let mut steps = Vec2::ZERO;
    ctx.input(|i| {
        for e in &i.events {
            if let egui::Event::MouseWheel { unit, delta, .. } = e {
                match unit {
                    egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => {
                        steps.y += delta.y.signum() * delta.y.abs().ceil().min(3.0);
                        steps.x += delta.x.signum() * delta.x.abs().ceil().min(3.0);
                    }
                    egui::MouseWheelUnit::Point => acc += *delta,
                }
            }
        }
    });
    while acc.y.abs() >= 50.0 {
        steps.y += acc.y.signum();
        acc.y -= 50.0 * acc.y.signum();
    }
    while acc.x.abs() >= 50.0 {
        steps.x += acc.x.signum();
        acc.x -= 50.0 * acc.x.signum();
    }
    ctx.data_mut(|d| d.insert_temp(acc_id, acc));
    steps
}

pub fn format_mib(bytes: u64) -> String {
    format!("{:.1} MiB", bytes as f64 / 1048576.0)
}

pub fn fmt1(msg: &str, a: &dyn std::fmt::Display) -> String {
    pyfmt(&tr(msg), &[a], &[])
}

pub fn default_window_size(monitor: Option<Vec2>) -> Vec2 {
    let m = monitor.unwrap_or(vec2(1366.0, 768.0));
    vec2((m.x * 3.0 / 4.0).min(m.y * 5.0 / 8.0), m.y * 3.0 / 4.0)
}

pub fn prefs_dir_note() -> String {
    prefs::config_dir().display().to_string()
}

#[allow(unused)]
fn unused(_: CornerRadius) {}
