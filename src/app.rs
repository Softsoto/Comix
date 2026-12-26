//! app.rs - The Comix main window (port of main.py, ui.py, event.py,
//! thumbbar.py, status.py, lens.py, slideshow.py and cursor.py).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{pos2, vec2, Align2, Color32, ColorImage, Context, CornerRadius, CursorIcon, Id, Key, Pos2, Rect, Sense, TextureHandle, TextureOptions, Ui, Vec2, ViewportCommand};
use image::RgbaImage;

use crate::bookmarks::{Bookmark, BookmarksStore, ReadingLog, RecentFiles};
use crate::filehandler::{Entry, FileHandler, Nav};
use crate::gtk::{self, bg, fg};
use crate::i18n::{pyfmt, tr, trm};
use crate::icons::Icons;
use crate::imageops::{self, Enhance};
use crate::menu::{self, Act, Item, Keymap, MenuResult, PopupState};
use crate::prefs::{self, Prefs, ZOOM_MODE_BEST, ZOOM_MODE_HEIGHT, ZOOM_MODE_MANUAL, ZOOM_MODE_SIZE, ZOOM_MODE_WIDTH};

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
    left_tex: Option<PageTex>,
    right_tex: Option<PageTex>,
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

    // Added in 5.1.
    pub keymap: Keymap,
    pub reading: ReadingLog,
    clipboard: Option<arboard::Clipboard>,
    /// The page information box (Tab) is shown until this time.
    osd_until: Option<Instant>,
    /// Animated page: when it started and which frame is shown.
    anim: Option<(Instant, usize)>,
    anim_redraw: bool,
    /// Zoom (%) of the first displayed page, for Ctrl+wheel from any mode.
    scale_pct: f64,
    status_path: String,
    status_size: String,
    status_popup: Option<Pos2>,
    /// Keep the status message through the next redraw.
    msg_sticky: bool,

    // Added in 5.2.
    pub is_continuous: bool,
    pub(crate) cont: continuous::Cont,
    /// A click that turns the page unless it becomes a double click.
    pending_click: Option<f64>,
    /// Touch: where and when a one-finger swipe started; pinch zoom so far.
    touch_start: Option<(u64, Pos2, Instant)>,
    pinch: f32,
    /// Files sent by another Comix (single window).
    instance_rx: Option<crossbeam_channel::Receiver<crate::instance::Request>>,
    #[cfg(windows)]
    tray: Option<(crate::tray::Tray, crossbeam_channel::Receiver<crate::tray::TrayMsg>)>,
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
            zoom_mode: prefs.default_zoom_mode.min(ZOOM_MODE_SIZE),
            manual_zoom: 100.0,
            enhancer: Enhance::default(),
            keymap: Keymap::new(&prefs.keybindings),
            reading: ReadingLog::load(),
            clipboard: None,
            osd_until: None,
            anim: None,
            anim_redraw: false,
            scale_pct: 100.0,
            status_path: String::new(),
            status_size: String::new(),
            status_popup: None,
            msg_sticky: false,
            is_continuous: prefs.default_continuous,
            cont: Default::default(),
            pending_click: None,
            touch_start: None,
            pinch: 1.0,
            instance_rx: None,
            #[cfg(windows)]
            tray: None,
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
        crate::prefs::set_temp_dir(&app.prefs.temp_dir);
        crate::theme::apply(ctx, &crate::theme::find(&app.prefs.theme));
        imageops::set_color_management(app.prefs.color_management);
        app.update_single_instance(ctx);
        app
    }

    /// Listen for other Comix processes when "only one window" is on.
    pub fn update_single_instance(&mut self, ctx: &Context) {
        if self.prefs.single_instance && self.instance_rx.is_none() {
            let (tx, rx) = crossbeam_channel::unbounded();
            let c = ctx.clone();
            if crate::instance::listen(move |r| {
                let _ = tx.send(r);
                #[cfg(windows)]
                crate::tray::show_window();
                c.request_repaint();
            }) {
                self.instance_rx = Some(rx);
            }
        } else if !self.prefs.single_instance && self.instance_rx.is_some() {
            crate::instance::release();
            self.instance_rx = None;
        }
    }

    // ------------------------------------------------------------------
    // State helpers
    // ------------------------------------------------------------------

    /// True if two pages are currently displayed.
    pub fn displayed_double(&self) -> bool {
        !self.is_continuous
            && self.is_double_page
            && !self.is_virtual_double_page
            && self.fh.file_loaded
            && self.fh.get_current_page() != self.fh.get_number_of_pages()
    }

    fn bars_hidden(&self) -> bool {
        self.prefs.hide_all || (self.is_fullscreen && self.prefs.hide_all_in_fullscreen)
    }

    pub fn draw_image(&mut self, at_bottom: bool, scroll: bool) {
        if self.redraw.is_none() || self.anim_redraw {
            // A real redraw replaces a pending animation frame.
            self.anim_redraw = false;
            self.redraw = Some((at_bottom, scroll));
        }
    }

    pub fn set_message(&mut self, m: String) {
        self.status_message = Some(m);
    }

    /// Open a file chosen by the user: archives continue at the page where
    /// they were left (if that preference is set).
    pub fn open_file(&mut self, path: &Path, start_page: i64) {
        let mut page = start_page;
        let mut resumed = None;
        if start_page == 1 && self.prefs.store_last_read_page && path.is_file() {
            if let Some(p) = self.reading.resume_page(path) {
                page = p as i64;
                resumed = Some(p);
            }
        }
        self.open_file_at(path, page);
        if let (Some(p), true) = (resumed, self.fh.file_loaded) {
            self.set_message(fmt1("Continuing at page %d.", &p));
            self.msg_sticky = true;
        }
    }

    /// Open <path> at <start_page> (0 = the last page).
    pub fn open_file_at(&mut self, path: &Path, start_page: i64) {
        self.remember_page();
        let r = self.fh.open_file(path, start_page, self.is_double_page, &self.prefs);
        self.status_message = None;
        self.anim = None;
        if let Err(m) = r {
            if crate::archive::is_password_error(&m) {
                self.ask_password(path, start_page, m == crate::archive::PW_WRONG);
                self.clear();
                return;
            }
            eprintln!("comix: {}: {m}", path.display());
            self.set_message(m);
            self.msg_sticky = true;
            if !self.fh.file_loaded {
                self.clear();
            }
        }
        if self.fh.file_loaded && self.prefs.store_recent_file_info {
            self.recent.add(path);
        }
        if self.fh.file_loaded && self.fh.archive_type.is_some() && self.prefs.auto_add_to_recent {
            crate::librarywin::add_to_recent_collection(path.to_path_buf());
        }
        if let Some(parent) = path.parent() {
            self.prefs.path_of_last_browsed_in_filechooser = parent.to_string_lossy().into_owned();
        }
        self.dialogs.on_file_changed();
        self.thumbbar_clear();
        self.new_page(false);
    }

    fn ask_password(&mut self, path: &Path, page: i64, wrong: bool) {
        let name = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let secondary = if wrong { tr("The password is not correct. Try again.") } else { fmt1("%s is protected with a password.", &name) };
        let mut m = crate::dialogs::Msg::new("dialog-question", tr("Enter the password"), secondary, crate::dialogs::Buttons::OkCancel, crate::dialogs::MainMsg::Password(path.to_path_buf(), page));
        m.entry = Some(String::new());
        m.secret = true;
        m.check = Some((tr("Remember the password"), crate::secrets::recall(path).is_some()));
        self.dialogs.msg = Some(m);
    }

    /// Store the page of the open archive in the reading log.
    fn remember_page(&mut self) {
        if !self.prefs.store_last_read_page || !self.fh.file_loaded || self.fh.archive_type.is_none() {
            return;
        }
        if let Some(p) = self.fh.get_path_to_base() {
            self.reading.set(&p, self.fh.get_current_page(), self.fh.get_number_of_pages());
            self.reading.save();
        }
    }

    pub fn close_file(&mut self) {
        self.remember_page();
        self.fh.close_file();
        self.clear();
        self.anim = None;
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
            Nav::OpenFile(p, page) => self.open_file_at(&p, page),
        }
    }

    pub fn next_page(&mut self) {
        if self.is_continuous && self.fh.file_loaded {
            let cur = self.fh.current_index();
            if cur + 1 < self.fh.get_number_of_pages() {
                self.fh.set_page(cur + 2);
                self.cont.off = 0.0;
                self.cont_scroll(0.0);
                self.thumbbar.want_select_scroll = true;
                return;
            }
        }
        let dd = self.displayed_double();
        let n = self.fh.next_page(dd, &self.prefs);
        self.handle_nav(n, false);
    }

    pub fn previous_page(&mut self) {
        if self.is_continuous && self.fh.file_loaded {
            let cur = self.fh.current_index();
            if self.cont.off > 0.5 || cur > 0 {
                // To the top of this page, or of the one before.
                if self.cont.off <= 0.5 {
                    self.fh.set_page(cur);
                }
                self.cont.off = 0.0;
                self.cont_scroll(0.0);
                self.thumbbar.want_select_scroll = true;
                return;
            }
        }
        let dbl = self.is_double_page && !self.is_continuous;
        let n = self.fh.previous_page(dbl, &self.prefs);
        self.handle_nav(n, true);
    }

    pub fn first_page(&mut self) {
        if self.fh.first_page() {
            self.new_page(false);
        }
    }

    pub fn last_page(&mut self) {
        if self.fh.last_page(self.is_double_page && !self.is_continuous, &self.prefs) {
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
            Act::ZoomIn | Act::ZoomOut | Act::ZoomOriginal => loaded || self.zoom_mode == ZOOM_MODE_MANUAL,
            Act::Toolbar | Act::Menubar | Act::Statusbar | Act::Scrollbar | Act::Thumbnails => !self.prefs.hide_all,
            Act::ForwardTen | Act::BackTen | Act::Refresh | Act::CopyPage | Act::SavePage | Act::Osd | Act::NextDirectory | Act::PreviousDirectory | Act::Print => loaded,
            Act::GoToPage | Act::RandomPage => loaded && self.fh.get_number_of_pages() > 1,
            Act::DoublePage => !self.is_continuous,
            Act::NextArchive | Act::PreviousArchive => loaded && self.fh.archive_type.is_some(),
            Act::DeleteFile => loaded && self.fh.get_real_path().is_some(),
            Act::OpenWith(i) => loaded && self.prefs.openwith_commands.get(i).is_some_and(|c| !c.1.trim().is_empty()),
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
            Act::ZoomIn => self.zoom_by(1.15),
            Act::ZoomOut => self.zoom_by(1.0 / 1.15),
            Act::ZoomOriginal => {
                self.zoom_mode = ZOOM_MODE_MANUAL;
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
                    self.open_file_at(Path::new(&b.path), b.page as i64);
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
            Act::ForwardTen => {
                if self.fh.skip_pages(10) {
                    self.new_page(false);
                }
            }
            Act::BackTen => {
                if self.fh.skip_pages(-10) {
                    self.new_page(false);
                }
            }
            Act::NextArchive | Act::PreviousArchive => {
                let n = self.fh.next_archive(act == Act::NextArchive, &self.prefs);
                self.handle_nav(n, false);
            }
            Act::NextDirectory | Act::PreviousDirectory => {
                let n = self.fh.next_directory(act == Act::NextDirectory, &self.prefs);
                self.handle_nav(n, false);
            }
            Act::FitSize => self.set_zoom_mode(ZOOM_MODE_SIZE),
            Act::SaveAndQuit => {
                self.prefs.previous_quit_was_quit_and_save = true;
                self.quit_requested = true;
            }
            Act::Refresh => self.refresh_file(),
            Act::Minimize => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
            Act::CopyPage => self.copy_page(),
            Act::SavePage => self.save_page(),
            Act::DeleteFile => self.ask_delete(),
            Act::Osd => {
                self.osd_until = match self.osd_until {
                    Some(t) if t > Instant::now() => None,
                    _ => Some(Instant::now() + Duration::from_secs(3)),
                };
            }
            Act::InvertColors => {
                self.enhancer.invert = !self.enhancer.invert;
                self.draw_image(false, false);
            }
            Act::OpenWith(i) => self.run_command(i),
            Act::EditCommands => self.dialogs.open_prefs_tab(crate::dialogs::PREFS_TAB_OPENWITH),
            Act::AutoRotate(m) => {
                self.prefs.auto_rotate_depending_on_size = m;
                self.draw_image(false, true);
            }
            Act::StatusField(f) => self.prefs.statusbar_fields ^= f,
            Act::Continuous => self.set_continuous(!self.is_continuous),
            Act::GoToPage => self.dialogs.open_goto(self.fh.get_current_page()),
            Act::RandomPage => self.random_page(),
            Act::Print => self.print_page(),
        }
    }

    /// Show a page chosen at random (MComix #96), never the current one.
    fn random_page(&mut self) {
        let n = self.fh.get_number_of_pages();
        if n < 2 {
            return;
        }
        use std::hash::{BuildHasher, Hasher};
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
        let cur = self.fh.get_current_page();
        let mut p = (h.finish() % (n as u64 - 1)) as usize + 1;
        if p >= cur {
            p += 1;
        }
        self.set_page(p);
    }

    /// Print the current page (MComix #77): Windows shows its print
    /// dialog for images; Linux sends it to the default printer with lp.
    fn print_page(&mut self) {
        let cur = self.fh.get_current_page();
        let d = self.fh.get_page(cur);
        let dir = crate::prefs::temp_dir().join("comix-print");
        let _ = std::fs::create_dir_all(&dir);
        let name = self.fh.get_page_name(cur).rsplit(['/', '\\']).next().unwrap_or("page").rsplit_once('.').map(|s| s.0.to_string()).unwrap_or_else(|| "page".into());
        let path = dir.join(format!("{name}.png"));
        let mut img = d.img.clone();
        let rot = (self.prefs.rotation + if self.prefs.auto_rotate_from_exif { d.implied_rotation } else { 0 }) % 360;
        img = imageops::rotate(img, rot);
        if let Err(e) = img.save(&path) {
            self.set_message(format!("{}: {e}", tr("The page could not be printed")));
            return;
        }
        match crate::openwith::print_file(&path) {
            Ok(()) => self.set_message(tr("The page was sent to the printer.")),
            Err(e) => self.set_message(format!("{}: {e}", tr("The page could not be printed"))),
        }
    }

    /// Zoom in or out from the current scale; fit modes switch to manual
    /// zoom at the scale they were showing.
    fn zoom_by(&mut self, factor: f64) {
        if self.zoom_mode != ZOOM_MODE_MANUAL {
            self.manual_zoom = self.scale_pct.clamp(10.0, 1000.0);
            self.zoom_mode = ZOOM_MODE_MANUAL;
        }
        let mut z = self.manual_zoom * factor;
        if 95.0 < z && z < 105.0 {
            z = 100.0;
        }
        self.manual_zoom = z.clamp(10.0, 1000.0);
        self.draw_image(false, true);
    }

    /// Decode the pages again (after a change of the colour settings).
    pub fn reload_pages(&mut self) {
        if self.fh.file_loaded {
            self.refresh_file();
        }
    }

    /// Read the file again from disk (it may have changed).
    fn refresh_file(&mut self) {
        let page = self.fh.get_current_page() as i64;
        if self.fh.archive_type.is_some() {
            if let Some(p) = self.fh.get_path_to_base() {
                self.open_file_at(&p, page);
            }
        } else if let Some(p) = self.fh.get_real_path() {
            self.open_file_at(&p, 1);
        }
    }

    /// Original bytes and file name of the current page.
    fn page_data(&self) -> Option<(Vec<u8>, String)> {
        let cur = self.fh.get_current_page();
        let bytes = self.fh.page_bytes(cur)?;
        let name = self.fh.get_page_name(cur).rsplit(['/', '\\']).next().unwrap_or_default().to_string();
        Some((bytes.to_vec(), name))
    }

    fn copy_page(&mut self) {
        let d = self.fh.get_page(self.fh.get_current_page());
        let (w, h) = d.img.dimensions();
        if self.clipboard.is_none() {
            self.clipboard = arboard::Clipboard::new().ok();
        }
        let data = arboard::ImageData { width: w as usize, height: h as usize, bytes: std::borrow::Cow::Borrowed(d.img.as_raw()) };
        let ok = self.clipboard.as_mut().map(|c| c.set_image(data).is_ok()).unwrap_or(false);
        self.set_message(if ok { tr("The page was copied to the clipboard.") } else { tr("The page could not be copied to the clipboard.") });
    }

    fn save_page(&mut self) {
        let Some((bytes, name)) = self.page_data() else { return };
        let mut d = rfd::FileDialog::new().set_title(tr("Save page as")).set_file_name(&name);
        let dir = Path::new(&self.prefs.path_of_last_saved_in_filechooser);
        if dir.is_dir() {
            d = d.set_directory(dir);
        }
        let Some(dest) = d.save_file() else { return };
        match std::fs::write(&dest, bytes) {
            Ok(_) => {
                if let Some(p) = dest.parent() {
                    self.prefs.path_of_last_saved_in_filechooser = p.to_string_lossy().into_owned();
                }
                self.set_message(fmt1("Saved %s", &dest.display()));
            }
            Err(e) => self.set_message(format!("{}: {}", fmt1("Could not save %s", &dest.display()), e)),
        }
    }

    fn ask_delete(&mut self) {
        let Some(path) = (if self.fh.archive_type.is_some() { self.fh.get_path_to_base() } else { self.fh.get_real_path() }) else { return };
        let name = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        self.dialogs.msg = Some(crate::dialogs::Msg::new(
            "dialog-question",
            fmt1("Move %s to the trash?", &name),
            tr("The file will be moved to the trash of the system, where it can be restored."),
            crate::dialogs::Buttons::YesNo,
            crate::dialogs::MainMsg::DeleteFile(path),
        ));
    }

    /// Move <path> (the open archive or image) to the trash and go on with
    /// the next one.
    pub fn delete_file(&mut self, path: &Path) {
        let archive = self.fh.archive_type.is_some();
        let next = if archive {
            match self.fh.next_archive(true, &self.prefs) {
                Nav::OpenFile(p, _) => Some((p, 1)),
                _ => match self.fh.next_archive(false, &self.prefs) {
                    Nav::OpenFile(p, _) => Some((p, 1)),
                    _ => None,
                },
            }
        } else {
            let cur = self.fh.get_current_page();
            let n = self.fh.get_number_of_pages();
            let other = if cur < n { cur + 1 } else { cur.saturating_sub(1) };
            match self.fh.get_page_entry(other) {
                Some(Entry::Disk(p)) if other >= 1 && other != cur => Some((p, 1)),
                _ => None,
            }
        };
        self.close_file();
        crate::archive::cleanup();
        // The extracting thread may still hold the file open for a moment
        // (Windows does not let open files be moved).
        let mut result = trash::delete(path);
        for _ in 0..10 {
            if result.is_ok() || !path.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
            result = trash::delete(path);
        }
        match result {
            Ok(_) => {
                if let Some((p, page)) = next {
                    self.open_file_at(&p, page);
                }
                let name = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                self.set_message(fmt1("%s was moved to the trash.", &name));
                self.msg_sticky = self.fh.file_loaded;
            }
            Err(e) => {
                self.open_file_at(path, 1);
                self.set_message(format!("{}: {}", tr("The file could not be moved to the trash"), e));
            }
        }
    }

    /// Run the "Open with" command <i> on the current page.
    fn run_command(&mut self, i: usize) {
        let Some((label, cmd)) = self.prefs.openwith_commands.get(i).cloned() else { return };
        let archive = if self.fh.archive_type.is_some() { self.fh.get_path_to_base() } else { None };
        // Pages inside archives are written to a temporary file first.
        let image = match self.fh.get_page_entry(self.fh.get_current_page()) {
            Some(Entry::Disk(p)) => Some(p),
            _ => self.page_data().and_then(|(b, name)| {
                let dir = crate::prefs::temp_dir().join("comix-openwith");
                let _ = std::fs::create_dir_all(&dir);
                let p = dir.join(if name.is_empty() { "page".into() } else { name });
                std::fs::write(&p, b).ok().map(|_| p)
            }),
        };
        let dir = archive.as_ref().or(image.as_ref()).and_then(|p| p.parent()).map(Path::to_path_buf);
        match crate::openwith::run(&cmd, image.as_deref(), archive.as_deref(), dir.as_deref()) {
            Ok(_) => self.set_message(fmt1("Running %s", &label)),
            Err(e) => self.set_message(format!("{}: {}", fmt1("Could not run %s", &label), e)),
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
        let path = path.to_string_lossy().into_owned();
        // Moving the bookmark of a book keeps its note.
        let note = self.bookmarks.bookmarks.iter().find(|b| b.path == path).map(|b| b.note.clone()).unwrap_or_default();
        self.bookmarks.add(Bookmark {
            name: self.fh.get_pretty_current_filename(),
            path,
            page: self.fh.get_current_page(),
            numpages: self.fh.get_number_of_pages(),
            archive_type: self.fh.archive_type.map(|t| t.to_int()),
            note,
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
            .add_filter(tr("All Archives"), crate::archive::ARCHIVE_EXTS)
            .add_filter(tr("All images"), &["jpg", "jpeg", "png", "gif", "tif", "tiff", "webp", "bmp", "jxl"])
            .add_filter(tr("ZIP archives"), &["cbz", "zip"])
            .add_filter(tr("RAR archives"), &["cbr", "rar"])
            .add_filter(tr("Tar archives"), &["cbt", "tar", "gz", "tgz", "bz2", "tbz", "xz", "txz"])
            .add_filter(tr("7z archives"), &["cb7", "7z"])
            .add_filter(tr("PDF documents"), &["pdf"])
            .add_filter(tr("Kindle books"), &["azw3", "mobi"])
            .add_filter(tr("LHA archives"), &["lha", "lzh"]);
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

    fn i(&self, act: Act, label: &str, icon: Option<&'static str>) -> Item {
        Item::act(act, trm(label), icon, &self.keymap.accel(act), self.sensitive(act))
    }

    fn auto_rotate_menu(&self) -> Item {
        let m = self.prefs.auto_rotate_depending_on_size;
        let r = |v: u8, label: &str| Item::radio(Act::AutoRotate(v), tr(label), "", m == v, true);
        Item::Sub {
            label: tr("Rotate by page size"),
            icon: None,
            sensitive: true,
            items: vec![
                r(prefs::AUTOROTATE_NEVER, "Never"),
                Item::Sep,
                r(prefs::AUTOROTATE_WIDE_90, "Wide pages 90 degrees CW"),
                r(prefs::AUTOROTATE_WIDE_270, "Wide pages 90 degrees CCW"),
                r(prefs::AUTOROTATE_TALL_90, "Tall pages 90 degrees CW"),
                r(prefs::AUTOROTATE_TALL_270, "Tall pages 90 degrees CCW"),
            ],
        }
    }

    fn openwith_menu(&self) -> Item {
        let mut items: Vec<Item> = self
            .prefs
            .openwith_commands
            .iter()
            .enumerate()
            .take(9)
            .map(|(i, (label, _))| {
                let label = if label.trim().is_empty() { fmt1("Command %d", &(i + 1)) } else { label.clone() };
                Item::act(Act::OpenWith(i), label, None, &self.keymap.accel(Act::OpenWith(i)), self.sensitive(Act::OpenWith(i)))
            })
            .collect();
        if !items.is_empty() {
            items.push(Item::Sep);
        }
        items.push(Item::act(Act::EditCommands, tr("Edit commands..."), Some("edit"), "", true));
        Item::Sub { label: trm("Open _with"), icon: None, items, sensitive: true }
    }

    /// Fields of the statusbar (right click on it).
    fn statusbar_items(&self) -> Vec<Item> {
        let f = self.prefs.statusbar_fields;
        [
            (prefs::STATUS_PAGE, "Page number"),
            (prefs::STATUS_RESOLUTION, "Resolution"),
            (prefs::STATUS_PATH, "Path"),
            (prefs::STATUS_FILENAME, "File name"),
            (prefs::STATUS_FILESIZE, "File size"),
        ]
        .into_iter()
        .map(|(b, l)| Item::check(Act::StatusField(b), tr(l), "", f & b != 0, true))
        .collect()
    }

    fn transform_menu(&self) -> Item {
        Item::Sub {
            label: trm("_Transform"),
            icon: Some("comix-transform"),
            sensitive: true,
            items: vec![
                self.i(Act::Rotate90, "_Rotate 90 degrees CW", Some("comix-rotate-90")),
                self.i(Act::Rotate270, "Rotat_e 90 degrees CCW", Some("comix-rotate-270")),
                self.i(Act::Rotate180, "Rotate 180 de_grees", Some("comix-rotate-180")),
                Item::Sep,
                self.i(Act::FlipHoriz, "Fli_p horizontally", Some("comix-flip-horizontal")),
                self.i(Act::FlipVert, "Flip _vertically", Some("comix-flip-vertical")),
                Item::Sep,
                self.auto_rotate_menu(),
                Item::Sep,
                Item::check(Act::KeepTransformation, trm("_Keep transformation"), &self.keymap.accel(Act::KeepTransformation), self.prefs.keep_transformation, true),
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
                Item::check(Act::Menubar, trm("_Menubar"), &self.keymap.accel(Act::Menubar), self.prefs.show_menubar, s),
                Item::check(Act::Toolbar, trm("_Toolbar"), &self.keymap.accel(Act::Toolbar), self.prefs.show_toolbar, s),
                Item::check(Act::Statusbar, trm("St_atusbar"), &self.keymap.accel(Act::Statusbar), self.prefs.show_statusbar, s),
                Item::check(Act::Scrollbar, trm("S_crollbars"), &self.keymap.accel(Act::Scrollbar), self.prefs.show_scrollbar, s),
                Item::check(Act::Thumbnails, trm("Th_umbnails"), &self.keymap.accel(Act::Thumbnails), self.prefs.show_thumbnails, s),
                Item::Sep,
                Item::check(Act::HideAll, trm("H_ide all"), &self.keymap.accel(Act::HideAll), self.prefs.hide_all, true),
            ],
        }
    }

    fn zoom_radios(&self) -> Vec<Item> {
        vec![
            Item::radio(Act::BestFit, trm("_Best fit mode"), &self.keymap.accel(Act::BestFit), self.zoom_mode == ZOOM_MODE_BEST, true),
            Item::radio(Act::FitWidth, trm("Fit _width mode"), &self.keymap.accel(Act::FitWidth), self.zoom_mode == ZOOM_MODE_WIDTH, true),
            Item::radio(Act::FitHeight, trm("Fit _height mode"), &self.keymap.accel(Act::FitHeight), self.zoom_mode == ZOOM_MODE_HEIGHT, true),
            Item::radio(Act::FitSize, trm("Fit to _size mode"), &self.keymap.accel(Act::FitSize), self.zoom_mode == ZOOM_MODE_SIZE, true),
            Item::radio(Act::FitManual, trm("M_anual zoom mode"), &self.keymap.accel(Act::FitManual), self.zoom_mode == ZOOM_MODE_MANUAL, true),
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
                    self.i(Act::Open, "_Open...", Some("open")),
                    self.i(Act::Library, "_Library...", Some("comix-library")),
                    self.i(Act::Refresh, "Re_fresh", Some("refresh")),
                    Item::Sep,
                    self.i(Act::SavePage, "_Save page as...", Some("save-as")),
                    self.i(Act::Print, "_Print page...", None),
                    self.i(Act::EditArchive, "_Edit archive...", Some("edit")),
                    self.openwith_menu(),
                    self.i(Act::DeleteFile, "Move to _trash...", Some("delete")),
                    Item::Sep,
                    self.i(Act::Properties, "_Properties", Some("properties")),
                    self.i(Act::Comments, "_View comments...", Some("comix-comments")),
                    Item::Sep,
                    Item::Sub { label: trm("Open _recent"), icon: None, items: recent, sensitive: true },
                    Item::Sep,
                    self.i(Act::Minimize, "Mi_nimize", None),
                    self.i(Act::Close, "_Close", Some("stop")),
                    self.i(Act::SaveAndQuit, "_Save and quit", None),
                    self.i(Act::Quit, "_Quit", Some("quit")),
                ]
            }
            1 => vec![
                self.i(Act::CopyPage, "_Copy page", Some("copy")),
                Item::Sep,
                self.i(Act::ThumbnailMaintenance, "_Thumbnail maintenance...", Some("comix-thumbnails")),
                self.i(Act::Preferences, "Pr_eferences", Some("preferences")),
            ],
            2 => {
                let mut v = vec![
                    Item::check(Act::Fullscreen, trm("_Fullscreen"), &self.keymap.accel(Act::Fullscreen), self.is_fullscreen, true),
                    Item::check(Act::DoublePage, trm("_Double page mode"), &self.keymap.accel(Act::DoublePage), self.is_double_page, !self.is_continuous),
                    Item::check(Act::Continuous, trm("_Continuous mode (webtoon)"), &self.keymap.accel(Act::Continuous), self.is_continuous, true),
                    Item::check(Act::MangaMode, trm("_Manga mode"), &self.keymap.accel(Act::MangaMode), self.is_manga_mode, true),
                    Item::Sep,
                ];
                v.extend(self.zoom_radios());
                v.extend([
                    Item::Sep,
                    self.i(Act::EnhanceImage, "_Enhance image...", Some("comix-enhance-image")),
                    Item::check(Act::InvertColors, trm("_Invert colours"), &self.keymap.accel(Act::InvertColors), self.enhancer.invert, true),
                    Item::Sep,
                    Item::check(Act::Lens, trm("Magnifying _glass"), &self.keymap.accel(Act::Lens), self.lens_active, true),
                    self.i(Act::Osd, "Show page information", None),
                    Item::Sep,
                    self.transform_menu(),
                    Item::Sub {
                        label: trm("Manual _Zoom"),
                        icon: Some("comix-zoom"),
                        sensitive: true,
                        items: vec![
                            self.i(Act::ZoomIn, "_Zoom in", None),
                            self.i(Act::ZoomOut, "Zoom _out", None),
                            self.i(Act::ZoomOriginal, "O_riginal size", None),
                        ],
                    },
                    Item::Sep,
                    self.toolbars_menu(),
                ]);
                v
            }
            3 => vec![
                self.i(Act::NextPage, "_Next page", Some("go-next")),
                self.i(Act::PreviousPage, "_Previous page", Some("go-previous")),
                self.i(Act::FirstPage, "_First page", Some("go-first")),
                self.i(Act::LastPage, "_Last page", Some("go-last")),
                Item::Sep,
                self.i(Act::ForwardTen, "Forward ten pages", None),
                self.i(Act::BackTen, "Back ten pages", None),
                self.i(Act::GoToPage, "_Go to page...", Some("jump")),
                self.i(Act::RandomPage, "_Random page", None),
                Item::Sep,
                self.i(Act::NextArchive, "Next archive", None),
                self.i(Act::PreviousArchive, "Previous archive", None),
                self.i(Act::NextDirectory, "Next directory", None),
                self.i(Act::PreviousDirectory, "Previous directory", None),
                Item::Sep,
                Item::Action {
                    act: Act::Slideshow,
                    label: trm("Run _slideshow"),
                    icon: Some("play"),
                    accel: self.keymap.accel(Act::Slideshow),
                    sensitive: self.sensitive(Act::Slideshow),
                    kind: menu::Kind::Check(self.slideshow_running),
                },
            ],
            4 => {
                let mut v = vec![
                    self.i(Act::AddBookmark, "_Add bookmark", Some("comix-add-bookmark")),
                    self.i(Act::EditBookmarks, "_Edit bookmarks...", None),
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
                v.push(self.i(Act::ClearBookmarks, "_Clear bookmarks...", Some("clear")));
                v
            }
            _ => vec![self.i(Act::About, "_About", Some("about"))],
        }
    }

    fn popup_items(&self) -> Vec<Item> {
        let mut v = vec![
            self.i(Act::NextPage, "_Next page", Some("go-next")),
            self.i(Act::PreviousPage, "_Previous page", Some("go-previous")),
            Item::Sep,
            Item::check(Act::Fullscreen, trm("_Fullscreen"), &self.keymap.accel(Act::Fullscreen), self.is_fullscreen, true),
            Item::check(Act::DoublePage, trm("_Double page mode"), &self.keymap.accel(Act::DoublePage), self.is_double_page, !self.is_continuous),
            Item::check(Act::Continuous, trm("_Continuous mode (webtoon)"), &self.keymap.accel(Act::Continuous), self.is_continuous, true),
            Item::check(Act::MangaMode, trm("_Manga mode"), &self.keymap.accel(Act::MangaMode), self.is_manga_mode, true),
            Item::Sep,
            self.i(Act::GoToPage, "_Go to page...", Some("jump")),
            Item::Sep,
        ];
        v.extend(self.zoom_radios());
        v.push(Item::Sep);
        v.push(self.transform_menu());
        v.push(self.toolbars_menu());
        v.push(Item::Sep);
        v.push(self.i(Act::CopyPage, "_Copy page", Some("copy")));
        v.push(self.openwith_menu());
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
            let shift = m.shift;
            if let Some(a) = self.keymap.lookup(key, m) {
                self.activate(ctx, a);
                continue;
            }
            if self.is_continuous && self.fh.file_loaded {
                let view = self.last_area_px.y;
                match key {
                    Key::ArrowDown => self.cont_scroll_flipping(50.0),
                    Key::ArrowUp => self.cont_scroll_flipping(-50.0),
                    Key::ArrowRight => self.hval += 50.0,
                    Key::ArrowLeft => self.hval = (self.hval - 50.0).max(0.0),
                    // Space: most of a screen; at the end, the next book.
                    Key::Space => {
                        let d = (view * 0.9).floor() * if shift { -1.0 } else { 1.0 };
                        if !self.cont_scroll(d) {
                            if shift { self.previous_page() } else { self.next_page() }
                        }
                    }
                    _ => {}
                }
                if matches!(key, Key::ArrowDown | Key::ArrowUp | Key::ArrowRight | Key::ArrowLeft | Key::Space) {
                    continue;
                }
            }
            let best = self.zoom_mode == ZOOM_MODE_BEST;
            match key {
                Key::Escape => {
                    if self.is_fullscreen {
                        self.set_fullscreen(ctx, false);
                    } else if self.prefs.escape_quits {
                        self.quit_requested = true;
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

    /// Space between the two pages in double page mode (pixels).
    fn gap(&self) -> f32 {
        self.prefs.space_between_two_pages.min(200) as f32
    }

    fn box_size(&self) -> Vec2 {
        if self.right_tex.is_some() {
            vec2(self.left_size.x + self.gap() + self.right_size.x, self.left_size.y.max(self.right_size.y))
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
            Some(HBound::First) => hu = (hu - self.right_size.x - self.gap()).max(0.0),
            Some(HBound::Second) => hl = self.left_size.x + self.gap(),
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
            Some(Fixed::StartSecond) => nh = self.left_size.x + self.gap(),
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
        // Pages bigger than a texture are split in tiles (PageTex), so a
        // huge scan can be seen at 100 %; the limit only stops runaway zoom.
        let tile = ctx.input(|i| i.max_texture_side).max(2048) as u32;
        let max_side = MAX_PAGE_SIDE as i64;
        let aw = area_px.x.max(1.0) as i64;
        let ah = area_px.y.max(1.0) as i64;
        let mut sw: i64 = if self.zoom_mode == ZOOM_MODE_HEIGHT { -1 } else { aw };
        let mut sh: i64 = if self.zoom_mode == ZOOM_MODE_WIDTH { -1 } else { ah };
        let mut scale_up = self.prefs.stretch;
        if self.zoom_mode == ZOOM_MODE_SIZE {
            // Fit to a fixed size: a width if one is given, else a height.
            if self.prefs.fit_to_size_width > 0 {
                (sw, sh) = (self.prefs.fit_to_size_width as i64, -1);
            } else {
                (sw, sh) = (-1, self.prefs.fit_to_size_height.max(1) as i64);
            }
            sw = sw.min(max_side);
            sh = sh.min(max_side);
            scale_up = true;
        }
        self.is_virtual_double_page = self.fh.get_virtual_double_page(self.is_double_page, &self.prefs);
        let checkered = self.prefs.checkered_bg_for_transparent_images;
        let rot_of = |d: &imageops::Decoded, p: &Prefs| {
            let mut r = p.rotation;
            if p.auto_rotate_from_exif {
                r = (r + d.implied_rotation) % 360;
            }
            // Rotation depending on the page size (MComix).
            let (mut w, mut h) = d.img.dimensions();
            if r == 90 || r == 270 {
                std::mem::swap(&mut w, &mut h);
            }
            let extra = match p.auto_rotate_depending_on_size {
                prefs::AUTOROTATE_WIDE_90 if w > h => 90,
                prefs::AUTOROTATE_WIDE_270 if w > h => 270,
                prefs::AUTOROTATE_TALL_90 if h > w => 90,
                prefs::AUTOROTATE_TALL_270 if h > w => 270,
                _ => 0,
            };
            (r + extra) % 360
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
        // Animated pages: the frame for the time since the page was shown.
        let elapsed = self.anim.map(|a| a.0.elapsed().as_millis() as u64).unwrap_or(0);
        let animate = self.prefs.animation;
        let frame_of = |d: &imageops::Decoded| if animate { d.frame_at(elapsed) } else { 0 };
        let animated;
        let shown_frame;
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
            let gap = self.gap() as i64;
            if self.zoom_mode == ZOOM_MODE_MANUAL {
                let rd = |d: (u32, u32), rot: u32| if rot == 90 || rot == 270 { (d.1, d.0) } else { d };
                let (lw, lh) = rd(ldim, lrot);
                let (rw, rh) = rd(rdim, rrot);
                sw = (self.manual_zoom * (lw + rw) as f64 / 100.0) as i64 + gap;
                sh = (self.manual_zoom * lh.max(rh) as f64 / 100.0) as i64;
                sw = sw.min(max_side * 2);
                sh = sh.min(max_side);
                scale_up = true;
            } else if self.zoom_mode == ZOOM_MODE_SIZE && sw > 0 {
                // The fixed width is for each page.
                sw = sw * 2 + gap;
            }
            let (b1, b2) = imageops::fit_2_boxes(ldim, rdim, sw, sh, lrot, rrot, gap);
            let s1 = imageops::fit_in_rectangle_size(ldim.0, ldim.1, b1.0, b1.1, scale_up, lrot);
            let s2 = imageops::fit_in_rectangle_size(rdim.0, rdim.1, b2.0, b2.1, scale_up, rrot);
            let (lf, rf) = (frame_of(&l), frame_of(&r));
            animated = l.frames.len() > 1 || r.frames.len() > 1;
            shown_frame = lf * 1000 + rf;
            let li = finish(imageops::scale_for_display(l.frame(lf), l.has_alpha, s1.0, s1.1, lrot, checkered), &self.prefs, &self.enhancer, l.has_alpha);
            let ri = finish(imageops::scale_for_display(r.frame(rf), r.has_alpha, s2.0, s2.1, rrot, checkered), &self.prefs, &self.enhancer, r.has_alpha);
            let rotated_w = |d: (u32, u32), rot: u32| if rot == 90 || rot == 270 { d.1 } else { d.0 };
            let lp = 100.0 * li.width() as f64 / rotated_w(ldim, lrot).max(1) as f64;
            let rp = 100.0 * ri.width() as f64 / rotated_w(rdim, rrot).max(1) as f64;
            self.scale_pct = lp;
            self.page_info = format!("{},{} / {}", cur, cur + 1, self.fh.get_number_of_pages());
            self.resolution = format!("{}x{} ({:.1}%), {}x{} ({:.1}%)", ldim.0, ldim.1, lp, rdim.0, rdim.1, rp);
            self.left_size = vec2(li.width() as f32, li.height() as f32);
            self.right_size = vec2(ri.width() as f32, ri.height() as f32);
            self.left_tex = Some(PageTex::new(ctx, "page-left", &li, tile));
            self.right_tex = Some(PageTex::new(ctx, "page-right", &ri, tile));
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
                // At most 256 Mpx (1 GiB) on screen, however big the zoom.
                let f = (MAX_PAGE_PIXELS as f64 / (sw.max(1) * sh.max(1)) as f64).sqrt();
                if f < 1.0 {
                    sw = (sw as f64 * f) as i64;
                    sh = (sh as f64 * f) as i64;
                }
                sw = sw.min(max_side);
                sh = sh.min(max_side);
                scale_up = true;
            }
            let s = imageops::fit_in_rectangle_size(ux, uy, sw, sh, scale_up, rot);
            let f = frame_of(&d);
            animated = d.frames.len() > 1;
            shown_frame = f;
            let img = finish(imageops::scale_for_display(d.frame(f), d.has_alpha, s.0, s.1, rot, checkered), &self.prefs, &self.enhancer, d.has_alpha);
            let pct = 100.0 * s.0 as f64 / ux.max(1) as f64;
            self.scale_pct = pct;
            self.page_info = format!("{} / {}", cur, self.fh.get_number_of_pages());
            self.resolution = format!("{}x{} ({:.1}%)", ux, uy, pct);
            self.left_size = vec2(img.width() as f32, img.height() as f32);
            self.right_size = Vec2::ZERO;
            self.left_tex = Some(PageTex::new(ctx, "page-left", &img, tile));
            self.right_tex = None;
            self.left_image = Some(img);
        }
        self.anim = match (animated && animate, self.anim) {
            (false, _) => None,
            (true, Some((start, _))) if self.anim_redraw => Some((start, shown_frame)),
            (true, _) => Some((Instant::now(), shown_frame)),
        };
        if self.anim_redraw {
            // Only the frame changed: keep the rest as it was.
            self.anim_redraw = false;
            return;
        }
        self.refresh_bg();
        self.status_filename = self.fh.get_pretty_current_filename();
        self.status_path = self.fh.get_path_to_base().map(|p| p.display().to_string()).unwrap_or_default();
        self.status_size = match self.fh.get_page_entry(cur) {
            Some(Entry::Disk(p)) => std::fs::metadata(p).map(|m| format_size(m.len())).unwrap_or_default(),
            _ => self.fh.page_bytes(cur).map(|b| format_size(b.len() as u64)).unwrap_or_default(),
        };
        if !std::mem::take(&mut self.msg_sticky) {
            self.status_message = None;
        }
        self.lens_key = None;
        self.dialogs.histogram_dirty = true;
    }

    /// Re-render when an animated page reaches its next frame.
    fn animation_tick(&mut self, ctx: &Context) {
        let Some((start, shown)) = self.anim else { return };
        if !self.fh.file_loaded || !self.prefs.animation {
            return;
        }
        let ms = start.elapsed().as_millis() as u64;
        let cur = self.fh.get_current_page();
        let want = if self.displayed_double() {
            let (mut l, mut r) = (self.fh.get_page(cur), self.fh.get_page(cur + 1));
            if self.is_manga_mode {
                std::mem::swap(&mut l, &mut r);
            }
            l.frame_at(ms) * 1000 + r.frame_at(ms)
        } else {
            self.fh.get_page(cur).frame_at(ms)
        };
        if want != shown && self.redraw.is_none() {
            self.anim_redraw = true;
            self.redraw = Some((false, false));
        }
        ctx.request_repaint_after(Duration::from_millis(15));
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
                let d = imageops::Decoded::still(thumb);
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
        gtk::fill(&p, list, gtk::base());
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
        let comic = gtk::style() == crate::theme::Style::Comic;
        let mut clicked: Option<usize> = None;
        let click_pos = if resp.clicked() { resp.interact_pointer_pos() } else { None };
        for (i, h) in heights.iter().enumerate() {
            let row = Rect::from_min_size(pos2(list.left(), y), vec2(list.width(), *h));
            y += h;
            if row.bottom() < list.top() || row.top() > list.bottom() {
                continue;
            }
            let selected = i == sel || (self.displayed_double() && i == sel + 1);
            if selected && !comic {
                gtk::row_selected_bg(&p, row);
            }
            if let Some(t) = self.thumbbar.thumbs[i].tex.as_ref() {
                let sz = vec2(t.resolution()[0] as f32, t.resolution()[1] as f32) / ppp;
                let r = Rect::from_center_size(row.center(), sz);
                let r = Rect::from_min_size(snap(r.min, ppp), sz);
                if comic {
                    // Panels of a page: inked frame, hard shadow, white gutter.
                    let l = gtk::look();
                    let fr = r.expand(1.0);
                    p.rect_filled(fr.translate(vec2(3.0, 3.0)), 0.0, l.ink);
                    if selected {
                        p.rect_filled(fr.expand(4.0), 0.0, l.sel_bg);
                    }
                    p.image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    gtk::border_w(&p, fr.expand(1.0), 0.0, l.line, l.ink);
                    if i == sel {
                        gtk::stamp(&p, pos2(r.center().x, r.bottom() - 14.0), &tr("HERE"), gtk::font_heading(15.0), l.accent, -0.22);
                    } else if i < sel {
                        gtk::stamp(&p, pos2(r.center().x, r.center().y), &tr("READ"), gtk::font_heading(12.0), gtk::mix(l.ink, l.base, 0.35), 0.18);
                    }
                } else {
                    p.image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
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
            ((area.x - other_w - image_size.x) / 2.0).floor().max(0.0) + other_w + self.gap()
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
        gtk::bar_bg(&p, rect, gtk::Bar::Menu);
        let mfont = gtk::menubar_font();
        let titles = self.menu_titles();
        let mut x = rect.left() + 2.0;
        let any_open = matches!(self.open_menu, Some(OpenMenu::Bar(_)));
        for (i, t) in titles.iter().enumerate() {
            let w = gtk::text_width(ui, t, mfont.clone()) + 16.0;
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
            p.text(r.center(), Align2::CENTER_CENTER, t, mfont.clone(), if is_open { gtk::sel_fg() } else { gtk::bar_fg(gtk::Bar::Menu) });
        }
        rect
    }

    fn menubar_item_x(&self, ui: &Ui, idx: usize, rect: Rect) -> f32 {
        let titles = self.menu_titles();
        let mut x = rect.left() + 2.0;
        for t in titles.iter().take(idx) {
            x += gtk::text_width(ui, t, gtk::menubar_font()) + 16.0;
        }
        x
    }

    fn draw_toolbar(&mut self, ui: &mut Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        gtk::bar_bg(&p, rect, gtk::Bar::Tool);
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
        if gtk::style() == crate::theme::Style::Comic {
            self.draw_masthead(&p, Rect::from_min_max(pos2(x + 10.0, rect.top()), pos2(rect.right() - 4.0 - total - 10.0, rect.bottom())));
        }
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

    /// The cover of a comic book in the toolbar: the COMIX logo, the issue
    /// number (the page) and the title of the book.
    fn draw_masthead(&self, p: &egui::Painter, r: Rect) {
        if r.width() < 110.0 {
            return;
        }
        let l = gtk::look();
        let p = p.with_clip_rect(r);
        let logo = gtk::font_heading(31.0);
        let lr = gtk::outlined_text(&p, pos2(r.left(), r.center().y + 1.0), Align2::LEFT_CENTER, "COMIX", logo, l.accent, l.ink, 2.0);
        if !self.fh.file_loaded {
            return;
        }
        // The issue number in a yellow burst.
        let c = pos2(lr.right() + 26.0, r.center().y);
        if c.x + 22.0 > r.right() {
            return;
        }
        gtk::starburst(&p, c, 18.0, 13.0, 12, l.sel_bg, egui::Stroke::new(1.5, l.ink));
        let num = (self.fh.current_index() + 1).to_string();
        p.text(c - vec2(0.0, 5.0), Align2::CENTER_CENTER, "N\u{ba}", gtk::font_heading(10.0), l.ink);
        p.text(c + vec2(0.0, 4.0), Align2::CENTER_CENTER, &num, gtk::font_heading(if num.len() > 2 { 12.0 } else { 15.0 }), l.ink);
        let x0 = c.x + 26.0;
        let room = r.right() - x0;
        if room < 40.0 {
            return;
        }
        let name = self.fh.get_pretty_current_filename();
        let title = std::path::Path::new(&name).file_stem().map(|s| s.to_string_lossy().to_uppercase()).unwrap_or_default();
        let f = gtk::font_heading(18.0);
        let ctx = p.ctx().clone();
        let t = gtk::ellipsize_middle(&ctx, &title, &f, room);
        p.text(pos2(x0, r.center().y + 1.0), Align2::LEFT_CENTER, t, f, l.ink);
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

    /// The statusbar fields chosen in the preferences, in order.
    fn status_fields(&self) -> Vec<&str> {
        let f = self.prefs.statusbar_fields;
        [
            (prefs::STATUS_PAGE, self.page_info.as_str()),
            (prefs::STATUS_RESOLUTION, self.resolution.as_str()),
            (prefs::STATUS_PATH, self.status_path.as_str()),
            (prefs::STATUS_FILENAME, self.status_filename.as_str()),
            (prefs::STATUS_FILESIZE, self.status_size.as_str()),
        ]
        .into_iter()
        .filter(|(b, s)| f & b != 0 && !s.is_empty())
        .map(|(_, s)| s)
        .collect()
    }

    fn draw_statusbar(&mut self, ui: &mut Ui, rect: Rect) {
        // Right click chooses the fields.
        let resp = ui.interact(rect, Id::unique("statusbar"), Sense::click());
        if resp.secondary_clicked() {
            self.status_popup = resp.interact_pointer_pos();
            self.popup_state = PopupState::default();
        }
        let p = ui.painter();
        gtk::bar_bg(p, rect, gtk::Bar::Status);
        let comic = gtk::style() == crate::theme::Style::Comic;
        // In the comic style messages are said in a balloon above the
        // statusbar, which stays a narrator's caption.
        if comic {
            if let Some(m) = &self.status_message {
                let l = gtk::look();
                let f = gtk::font_bold();
                let w = gtk::text_width(ui, m, f.clone()).min(rect.width() - 80.0);
                let body = Rect::from_min_size(pos2(rect.left() + 18.0, rect.top() - 50.0), vec2(w + 30.0, 32.0));
                let lp = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("status-balloon")));
                for s in gtk::balloon_shapes(body, pos2(body.left() + 40.0, rect.top() + 2.0), l.base, l.ink, l.line) {
                    lp.add(s);
                }
                let ctx = ui.ctx().clone();
                lp.text(body.center(), Align2::CENTER_CENTER, gtk::ellipsize_middle(&ctx, m, &f, w), f, l.ink);
            }
        }
        let text = match &self.status_message {
            Some(_) if comic => String::new(),
            Some(m) => format!(" {}", m),
            None if self.fh.file_loaded => {
                let s = format!(" {}", self.status_fields().join("      |      "));
                if comic { s.to_uppercase() } else { s }
            }
            None => String::new(),
        };
        let clip = p.with_clip_rect(rect.shrink2(vec2(2.0, 0.0)));
        clip.text(pos2(rect.left() + 2.0, rect.center().y), Align2::LEFT_CENTER, text, gtk::font(), gtk::bar_fg(gtk::Bar::Status));
        if !self.is_fullscreen {
            gtk::resize_grip(p, rect);
        }
    }

    fn main_area(&mut self, ui: &mut Ui, area: Rect, hscroll: Option<Rect>, vscroll: Option<Rect>) {
        if self.is_continuous {
            return self.cont_area(ui, area, hscroll, vscroll);
        }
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
        gtk::viewer_bg(&p, area, Color32::from_rgb(r, g, b));
        let bx = self.box_size();
        let pad_x = ((area_px.x - bx.x) / 2.0).floor().max(0.0);
        let pad_y = ((area_px.y - bx.y) / 2.0).floor().max(0.0);
        let origin_px = vec2(pad_x - self.hval, pad_y - self.vval);
        let to_pt = |v: Vec2| v / ppp;
        let base = snap(area.min, ppp);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        if let Some(t) = &self.left_tex {
            t.paint(&p, base + to_pt(origin_px.round()), ppp);
        }
        if let Some(t) = &self.right_tex {
            let off = origin_px + vec2(self.left_size.x + self.gap(), 0.0);
            t.paint(&p, base + to_pt(off.round()), ppp);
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
            if resp.double_clicked_by(egui::PointerButton::Primary) && self.prefs.double_click_fullscreen {
                // Double click: fullscreen on/off, without turning the page.
                self.pending_click = None;
                let on = !self.is_fullscreen;
                self.set_fullscreen(&ctx, on);
            } else if resp.clicked_by(egui::PointerButton::Primary) {
                if self.prefs.double_click_fullscreen {
                    // Wait to see if it becomes a double click.
                    self.pending_click = Some(ctx.input(|i| i.time));
                } else {
                    self.next_page();
                }
            }
            // Back/forward buttons of the mouse turn the pages.
            let (back, fwd) = ctx.input(|i| (i.pointer.button_pressed(egui::PointerButton::Extra1), i.pointer.button_pressed(egui::PointerButton::Extra2)));
            if back && resp.hovered() {
                self.previous_page();
            }
            if fwd && resp.hovered() {
                self.next_page();
            }
            self.touch_gestures(&ctx, area);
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
                let ctrl = ctx.input(|i| i.modifiers.command || i.events.iter().any(|e| matches!(e, egui::Event::MouseWheel { modifiers, .. } if modifiers.command)));
                if ctrl {
                    // Ctrl+wheel zooms (from any zoom mode).
                    if steps.y != 0.0 && self.fh.file_loaded {
                        self.zoom_by(1.15f64.powf(steps.y as f64));
                    }
                } else {
                    self.wheel(steps, middle_down);
                }
            }
        }
        if self.osd_until.is_some_and(|t| t > Instant::now()) && self.fh.file_loaded {
            self.draw_osd(&ctx, area);
            ctx.request_repaint_after(Duration::from_millis(250));
        } else if self.osd_until.is_some() {
            self.osd_until = None;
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

    /// The page information box (Tab), in the style of the info boxes of
    /// the library and the properties.
    fn draw_osd(&self, ctx: &Context, area: Rect) {
        let mut lines = vec![self.fh.get_pretty_current_filename()];
        lines.push(format!("{} {}", tr("Page"), self.page_info));
        lines.push(self.resolution.clone());
        if !self.status_size.is_empty() {
            lines.push(self.status_size.clone());
        }
        let font = gtk::font();
        let bold = gtk::font_bold();
        let w = lines
            .iter()
            .enumerate()
            .map(|(i, l)| ctx.fonts_mut(|f| f.layout_no_wrap(l.clone(), if i == 0 { bold.clone() } else { font.clone() }, fg()).size().x))
            .fold(0.0, f32::max)
            .min(area.width() - 40.0);
        let h = lines.len() as f32 * 19.0 + 18.0;
        let r = Rect::from_min_size(pos2(area.left() + 12.0, area.bottom() - h - 12.0), vec2(w + 24.0, h));
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("osd")));
        p.rect_filled(r, CornerRadius::ZERO, gtk::info_border());
        p.rect_filled(r.shrink(1.0), CornerRadius::ZERO, gtk::info_bg());
        let clip = p.with_clip_rect(r.shrink(6.0));
        for (i, l) in lines.iter().enumerate() {
            let f = if i == 0 { bold.clone() } else { font.clone() };
            clip.text(pos2(r.left() + 12.0, r.top() + 9.0 + i as f32 * 19.0), Align2::LEFT_TOP, l, f, fg());
        }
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

    /// Touch screens (MComix #91): a quick sideways swipe turns the page
    /// (when the page is not wider than the view), two fingers zoom.
    fn touch_gestures(&mut self, ctx: &Context, area: Rect) {
        let events: Vec<(u64, egui::TouchPhase, Pos2)> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Touch { id, phase, pos, .. } => Some((id.0, *phase, *pos)),
                    _ => None,
                })
                .collect()
        });
        let fingers = ctx.input(|i| i.multi_touch().map(|m| m.num_touches).unwrap_or(0));
        for (id, phase, pos) in events {
            match phase {
                egui::TouchPhase::Start if fingers <= 1 && area.contains(pos) => self.touch_start = Some((id, pos, Instant::now())),
                egui::TouchPhase::End => {
                    if let Some((sid, start, t)) = self.touch_start.take().filter(|s| s.0 == id) {
                        let _ = sid;
                        let d = pos - start;
                        let far = d.x.abs() > (area.width() * 0.12).max(60.0) && d.x.abs() > d.y.abs() * 2.0;
                        let can_scroll_x = self.h_upper() > 0.5 && !self.is_continuous;
                        if far && t.elapsed() < Duration::from_millis(800) && !can_scroll_x {
                            // Swiping to the left shows the next page (the
                            // other way round in manga mode).
                            if (d.x < 0.0) != self.is_manga_mode { self.next_page() } else { self.previous_page() }
                            self.pending_click = None;
                        }
                    }
                }
                egui::TouchPhase::Cancel => self.touch_start = None,
                _ => {}
            }
        }
        if let Some(m) = ctx.input(|i| i.multi_touch()) {
            if m.num_touches >= 2 {
                self.touch_start = None;
                self.pinch *= m.zoom_delta;
                // Zoom in steps, so the page is not redrawn on every frame.
                if (self.pinch - 1.0).abs() > 0.08 && self.fh.file_loaded {
                    self.zoom_by(self.pinch as f64);
                    self.pinch = 1.0;
                }
            }
        } else {
            self.pinch = 1.0;
        }
    }

    /// Notification area (Windows): hide the window there when it is
    /// minimized, and handle the menu of the icon.
    fn tray_logic(&mut self, ctx: &Context) {
        #[cfg(windows)]
        {
            if self.prefs.minimize_to_tray && self.tray.is_none() && crate::tray::has_hwnd() {
                let (tx, rx) = crossbeam_channel::unbounded();
                self.tray = crate::tray::Tray::new(ctx.clone(), tx, &tr("Show Comix"), &trm("_Quit")).map(|t| (t, rx));
            } else if !self.prefs.minimize_to_tray && self.tray.is_some() {
                self.tray = None;
            }
            let msgs: Vec<crate::tray::TrayMsg> = self.tray.as_ref().map(|t| t.1.try_iter().collect()).unwrap_or_default();
            for m in msgs {
                match m {
                    crate::tray::TrayMsg::Show => ctx.send_viewport_cmd(ViewportCommand::Focus),
                    crate::tray::TrayMsg::Quit => self.quit_requested = true,
                }
            }
        }
        #[cfg(not(windows))]
        let _ = ctx;
    }

    fn frame_logic(&mut self, ctx: &Context) {
        // A new theme (or skin being edited) brings its own icons.
        let key = crate::icons::key_for(&crate::theme::current(), ctx.pixels_per_point());
        if self.icons.key != key {
            self.icons = std::sync::Arc::new(Icons::load(ctx));
        }
        if !self.started {
            self.started = true;
            if let Some((p, page)) = self.pending_open.take() {
                if page == 1 { self.open_file(&p, 1) } else { self.open_file_at(&p, page) }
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
        self.animation_tick(ctx);
        // A single click turns the page once it cannot be a double click.
        if let Some(t) = self.pending_click {
            let wait = egui::Options::default().input_options.max_double_click_delay;
            let gone = ctx.input(|i| i.time) - t;
            if gone >= wait {
                self.pending_click = None;
                self.next_page();
            } else {
                ctx.request_repaint_after(Duration::from_secs_f64(wait - gone));
            }
        }
        // Files given to another Comix (only one window).
        let reqs: Vec<crate::instance::Request> = self.instance_rx.as_ref().map(|r| r.try_iter().collect()).unwrap_or_default();
        for r in reqs {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            if let Some((p, page)) = r {
                if page == 1 { self.open_file(&p, 1) } else { self.open_file_at(&p, page) }
            }
        }
        self.tray_logic(ctx);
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
        self.remember_page();
        if (self.prefs.auto_load_last_file || self.prefs.previous_quit_was_quit_and_save) && self.fh.file_loaded {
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
        if self.instance_rx.is_some() {
            crate::instance::release();
        }
        #[cfg(windows)]
        {
            self.tray = None;
        }
        self.prefs.save();
        self.bookmarks.save();
    }

    fn ui_main(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.frame_logic(&ctx);
        let full = ui.max_rect();
        gtk::fill(ui.painter(), full, bg());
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
            let want_v = self.is_continuous || self.zoom_mode == ZOOM_MODE_WIDTH || self.zoom_mode == ZOOM_MODE_MANUAL || self.zoom_mode == ZOOM_MODE_SIZE;
            let want_h = self.zoom_mode == ZOOM_MODE_HEIGHT || self.zoom_mode == ZOOM_MODE_MANUAL || self.zoom_mode == ZOOM_MODE_SIZE;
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
        } else if let Some(pos) = self.status_popup {
            let items = self.statusbar_items();
            let mut st = std::mem::take(&mut self.popup_state);
            let res = menu::show_popup(&ctx, Id::unique("status-menu"), pos, &items, &self.icons, &mut st, None);
            self.popup_state = st;
            match res {
                MenuResult::Act(a) => {
                    self.status_popup = None;
                    self.activate(&ctx, a);
                }
                MenuResult::Close => self.status_popup = None,
                MenuResult::None => {}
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

#[path = "continuous.rs"]
pub(crate) mod continuous;

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        #[cfg(windows)]
        if !crate::tray::has_hwnd() {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(h) = frame.window_handle() {
                if let RawWindowHandle::Win32(w) = h.as_raw() {
                    crate::tray::set_hwnd(w.hwnd.get());
                }
            }
        }
        let _ = frame;
        self.ui_main(ui);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        bg().to_normalized_gamma_f32()
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.terminate();
    }
}

/// Biggest side of a displayed page, in pixels (runaway zoom stops here).
pub const MAX_PAGE_SIDE: u32 = 65536;
pub const MAX_PAGE_PIXELS: u64 = 256 << 20;

/// A displayed page, in one texture or, when it is bigger than the graphics
/// card allows, in several tiles (MComix #152: huge images at 100 %).
pub struct PageTex {
    tiles: Vec<(TextureHandle, Rect)>,
}

impl PageTex {
    pub fn new(ctx: &Context, name: &str, img: &RgbaImage, tile: u32) -> PageTex {
        let (w, h) = img.dimensions();
        if w <= tile && h <= tile {
            let r = Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32));
            return PageTex { tiles: vec![(upload(ctx, name, img), r)] };
        }
        let mut tiles = Vec::new();
        for y in (0..h).step_by(tile as usize) {
            for x in (0..w).step_by(tile as usize) {
                let (tw, th) = (tile.min(w - x), tile.min(h - y));
                let part = image::imageops::crop_imm(img, x, y, tw, th).to_image();
                let r = Rect::from_min_size(pos2(x as f32, y as f32), vec2(tw as f32, th as f32));
                tiles.push((upload(ctx, &format!("{name}-{x}-{y}"), &part), r));
            }
        }
        PageTex { tiles }
    }

    pub fn tile_count(&self) -> usize {
        self.tiles.len()
    }

    /// Draw with the top left corner at <origin> (points); tile rects are
    /// in physical pixels.
    pub fn paint(&self, p: &egui::Painter, origin: Pos2, ppp: f32) {
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let clip = p.clip_rect();
        for (t, r) in &self.tiles {
            let rr = Rect::from_min_size(origin + r.min.to_vec2() / ppp, r.size() / ppp);
            if rr.intersects(clip) {
                p.image(t.id(), rr, uv, Color32::WHITE);
            }
        }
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

/// Size as shown in the statusbar.
pub fn format_size(bytes: u64) -> String {
    if bytes < 1024 * 1024 { format!("{:.1} KiB", bytes as f64 / 1024.0) } else { format_mib(bytes) }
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
