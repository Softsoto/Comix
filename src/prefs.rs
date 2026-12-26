//! prefs.rs - Preference handler (same keys and defaults as Comix 4.0.4).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const ZOOM_MODE_BEST: u8 = 0;
pub const ZOOM_MODE_WIDTH: u8 = 1;
pub const ZOOM_MODE_HEIGHT: u8 = 2;
pub const ZOOM_MODE_MANUAL: u8 = 3;
pub const ZOOM_MODE_SIZE: u8 = 4;

pub const SORT_NAME: u8 = 0;
pub const SORT_SIZE: u8 = 1;
pub const SORT_MODIFIED: u8 = 2;

/// Automatic rotation depending on the page size (MComix).
pub const AUTOROTATE_NEVER: u8 = 0;
pub const AUTOROTATE_WIDE_90: u8 = 1;
pub const AUTOROTATE_WIDE_270: u8 = 2;
pub const AUTOROTATE_TALL_90: u8 = 3;
pub const AUTOROTATE_TALL_270: u8 = 4;

/// Statusbar fields.
pub const STATUS_PAGE: u8 = 1;
pub const STATUS_RESOLUTION: u8 = 2;
pub const STATUS_PATH: u8 = 4;
pub const STATUS_FILENAME: u8 = 8;
pub const STATUS_FILESIZE: u8 = 16;

/// Library order.
pub const LIB_SORT_PATH: u8 = 0;
pub const LIB_SORT_NAME: u8 = 1;
pub const LIB_SORT_SIZE: u8 = 2;
pub const LIB_SORT_ADDED: u8 = 3;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub comment_extensions: Vec<String>,
    pub auto_load_last_file: bool,
    pub page_of_last_file: usize,
    pub path_to_last_file: String,
    pub auto_open_next_archive: bool,
    /// 16-bit per channel like GTK (r, g, b).
    pub bg_colour: (u16, u16, u16),
    pub checkered_bg_for_transparent_images: bool,
    pub cache: bool,
    pub stretch: bool,
    pub default_double_page: bool,
    pub default_fullscreen: bool,
    pub default_zoom_mode: u8,
    pub default_manga_mode: bool,
    pub lens_magnification: f32,
    pub lens_size: u32,
    pub no_double_page_for_wide_images: bool,
    pub double_step_in_double_page_mode: bool,
    pub show_page_numbers_on_thumbnails: bool,
    pub thumbnail_size: u32,
    pub create_thumbnails: bool,
    pub slideshow_delay: u32,
    pub smart_space_scroll: bool,
    pub flip_with_wheel: bool,
    pub smart_bg: bool,
    pub store_recent_file_info: bool,
    pub hide_all: bool,
    pub hide_all_in_fullscreen: bool,
    pub path_of_last_browsed_in_filechooser: String,
    pub show_menubar: bool,
    pub show_scrollbar: bool,
    pub show_statusbar: bool,
    pub show_toolbar: bool,
    pub show_thumbnails: bool,
    pub rotation: u32,
    pub auto_rotate_from_exif: bool,
    pub vertical_flip: bool,
    pub horizontal_flip: bool,
    pub keep_transformation: bool,
    pub window_width: f32,
    pub window_height: f32,
    pub window_x: Option<f32>,
    pub window_y: Option<f32>,
    pub library_cover_size: u32,
    pub auto_add_books_into_collections: bool,
    pub last_library_collection: Option<i64>,
    pub lib_window_width: f32,
    pub lib_window_height: f32,
    /// New in the revival: "auto" or a language code.
    pub language: String,

    // Added in 5.1 (features of MComix).
    pub auto_open_next_directory: bool,
    pub sort_by: u8,
    pub sort_descending: bool,
    pub archive_sort_literal: bool,
    pub store_last_read_page: bool,
    pub auto_add_to_recent: bool,
    pub show_first_page_alone: bool,
    pub space_between_two_pages: u32,
    pub fit_to_size_width: u32,
    pub fit_to_size_height: u32,
    pub auto_rotate_depending_on_size: u8,
    pub animation: bool,
    pub statusbar_fields: u8,
    /// Action name -> shortcuts, only for the actions the user changed.
    pub keybindings: std::collections::BTreeMap<String, Vec<String>>,
    /// "Open with" commands: (label, command line).
    pub openwith_commands: Vec<(String, String)>,
    pub escape_quits: bool,
    pub previous_quit_was_quit_and_save: bool,
    pub path_of_last_saved_in_filechooser: String,
    pub lib_sort_key: u8,
    pub lib_sort_descending: bool,
    pub scan_watched_on_library_open: bool,

    // Added in 5.2 (requests sent to MComix).
    pub double_click_fullscreen: bool,
    pub default_continuous: bool,
    /// Space between pages in continuous mode (pixels).
    pub continuous_gap: u32,
    pub color_management: bool,
    /// Folder for temporary files; empty = the one of the system.
    pub temp_dir: String,
    pub single_instance: bool,
    pub minimize_to_tray: bool,
    /// Theme or skin ("clearlooks", "vineta", "skin:<name>"...).
    pub theme: String,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            comment_extensions: vec!["txt".into(), "nfo".into()],
            auto_load_last_file: false,
            page_of_last_file: 1,
            path_to_last_file: String::new(),
            auto_open_next_archive: true,
            bg_colour: (5000, 5000, 5000),
            checkered_bg_for_transparent_images: true,
            cache: true,
            stretch: false,
            default_double_page: false,
            default_fullscreen: false,
            default_zoom_mode: ZOOM_MODE_BEST,
            default_manga_mode: false,
            lens_magnification: 2.0,
            lens_size: 200,
            no_double_page_for_wide_images: false,
            double_step_in_double_page_mode: true,
            show_page_numbers_on_thumbnails: true,
            thumbnail_size: 80,
            create_thumbnails: true,
            slideshow_delay: 3000,
            smart_space_scroll: true,
            flip_with_wheel: false,
            smart_bg: false,
            store_recent_file_info: true,
            hide_all: false,
            hide_all_in_fullscreen: true,
            path_of_last_browsed_in_filechooser: home_dir().to_string_lossy().into_owned(),
            show_menubar: true,
            show_scrollbar: true,
            show_statusbar: true,
            show_toolbar: true,
            show_thumbnails: true,
            rotation: 0,
            auto_rotate_from_exif: true,
            vertical_flip: false,
            horizontal_flip: false,
            keep_transformation: false,
            // Original: 3/4 of screen height, width min(3/4 w, 5/8 h).
            // Computed at runtime when the screen is known; these are fallbacks.
            window_width: 0.0,
            window_height: 0.0,
            window_x: None,
            window_y: None,
            library_cover_size: 128,
            auto_add_books_into_collections: true,
            last_library_collection: None,
            lib_window_width: 0.0,
            lib_window_height: 0.0,
            language: "auto".into(),
            auto_open_next_directory: true,
            sort_by: SORT_NAME,
            sort_descending: false,
            archive_sort_literal: false,
            store_last_read_page: true,
            auto_add_to_recent: true,
            show_first_page_alone: false,
            space_between_two_pages: 2,
            fit_to_size_width: 0,
            fit_to_size_height: 1800,
            auto_rotate_depending_on_size: AUTOROTATE_NEVER,
            animation: true,
            statusbar_fields: STATUS_PAGE | STATUS_RESOLUTION | STATUS_FILENAME,
            keybindings: Default::default(),
            openwith_commands: Vec::new(),
            escape_quits: false,
            previous_quit_was_quit_and_save: false,
            path_of_last_saved_in_filechooser: home_dir().to_string_lossy().into_owned(),
            lib_sort_key: LIB_SORT_PATH,
            lib_sort_descending: false,
            scan_watched_on_library_open: true,
            double_click_fullscreen: true,
            default_continuous: false,
            continuous_gap: 0,
            color_management: true,
            temp_dir: String::new(),
            single_instance: false,
            minimize_to_tray: false,
            theme: crate::theme::DEFAULT_ID.into(),
        }
    }
}

pub fn home_dir() -> PathBuf {
    directories::BaseDirs::new()
        .map(|b| b.home_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Configuration directory (preferences). Mirrors XDG on Linux
/// (~/.config/comix) and uses %APPDATA%\Comix on Windows.
pub fn config_dir() -> PathBuf {
    if let Ok(d) = std::env::var("COMIX_CONFIG_DIR") {
        return PathBuf::from(d);
    }
    directories::ProjectDirs::from("", "", "Comix")
        .map(|p| p.config_dir().to_path_buf())
        .unwrap_or_else(|| home_dir().join(".comix"))
}

/// Data directory (bookmarks, library, covers).
pub fn data_dir() -> PathBuf {
    if let Ok(d) = std::env::var("COMIX_DATA_DIR") {
        return PathBuf::from(d);
    }
    directories::ProjectDirs::from("", "", "Comix")
        .map(|p| p.data_dir().to_path_buf())
        .unwrap_or_else(|| home_dir().join(".comix"))
}

static TEMP_DIR: std::sync::RwLock<Option<PathBuf>> = std::sync::RwLock::new(None);

/// Use <dir> for temporary files (empty = the folder of the system).
pub fn set_temp_dir(dir: &str) {
    let d = dir.trim();
    *TEMP_DIR.write().unwrap() = (!d.is_empty()).then(|| PathBuf::from(d));
}

/// Folder for temporary files (MComix #114): the one chosen in the
/// preferences if it exists, else the folder of the system.
pub fn temp_dir() -> PathBuf {
    match TEMP_DIR.read().unwrap().clone() {
        Some(d) if d.is_dir() || std::fs::create_dir_all(&d).is_ok() => d,
        _ => std::env::temp_dir(),
    }
}

fn prefs_path() -> PathBuf {
    config_dir().join("preferences.json")
}

/// Keep a damaged file as <name>.bak (replacing an older copy) instead of
/// deleting it, so nothing the user set up is lost for good.
pub fn backup_corrupt(path: &std::path::Path) {
    let mut bak = path.as_os_str().to_owned();
    bak.push(".bak");
    let _ = std::fs::remove_file(&bak);
    if std::fs::rename(path, &bak).is_err() {
        let _ = std::fs::copy(path, &bak);
    }
}

impl Prefs {
    pub fn load() -> Prefs {
        let path = prefs_path();
        match std::fs::read_to_string(&path) {
            Ok(s) => match serde_json::from_str::<Prefs>(&s) {
                Ok(p) => p,
                Err(_) => {
                    eprintln!("! Corrupt preferences file \"{}\", kept as .bak", path.display());
                    let p = Prefs::salvage(&s);
                    backup_corrupt(&path);
                    p
                }
            },
            Err(_) => Prefs::default(),
        }
    }

    /// Keep every setting of a damaged file that can still be read (a
    /// wrong value loses only that setting, not the shortcuts and the rest).
    pub fn salvage(text: &str) -> Prefs {
        let Ok(serde_json::Value::Object(file)) = serde_json::from_str::<serde_json::Value>(text) else { return Prefs::default() };
        let Ok(serde_json::Value::Object(mut obj)) = serde_json::to_value(Prefs::default()) else { return Prefs::default() };
        for (k, v) in file {
            let old = obj.insert(k.clone(), v);
            if serde_json::from_value::<Prefs>(serde_json::Value::Object(obj.clone())).is_err() {
                match old {
                    Some(o) => obj.insert(k, o),
                    None => obj.remove(&k),
                };
            }
        }
        serde_json::from_value(serde_json::Value::Object(obj)).unwrap_or_default()
    }

    pub fn save(&self) {
        let path = prefs_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        }
    }

    pub fn bg_rgb8(&self) -> [u8; 3] {
        [
            (self.bg_colour.0 / 257) as u8,
            (self.bg_colour.1 / 257) as u8,
            (self.bg_colour.2 / 257) as u8,
        ]
    }
}
