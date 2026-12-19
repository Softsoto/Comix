//! prefs.rs - Preference handler (same keys and defaults as Comix 4.0.4).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const ZOOM_MODE_BEST: u8 = 0;
pub const ZOOM_MODE_WIDTH: u8 = 1;
pub const ZOOM_MODE_HEIGHT: u8 = 2;
pub const ZOOM_MODE_MANUAL: u8 = 3;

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

fn prefs_path() -> PathBuf {
    config_dir().join("preferences.json")
}

impl Prefs {
    pub fn load() -> Prefs {
        let path = prefs_path();
        match std::fs::read_to_string(&path) {
            Ok(s) => match serde_json::from_str::<Prefs>(&s) {
                Ok(p) => p,
                Err(_) => {
                    eprintln!("! Corrupt preferences file \"{}\", deleting...", path.display());
                    let _ = std::fs::remove_file(&path);
                    Prefs::default()
                }
            },
            Err(_) => Prefs::default(),
        }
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
