//! bookmarks.rs - Bookmarks store and recent files list.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Bookmark {
    pub name: String,
    pub path: String,
    pub page: usize,
    pub numpages: usize,
    /// Archive type as integer (None for plain images).
    pub archive_type: Option<i64>,
}

impl Bookmark {
    /// Menu label: "name, (page / numpages)".
    pub fn label(&self) -> String {
        format!("{}, ({} / {})", self.name, self.page, self.numpages)
    }
}

fn bookmarks_path() -> PathBuf {
    crate::prefs::data_dir().join("bookmarks.json")
}

#[derive(Default)]
pub struct BookmarksStore {
    pub bookmarks: Vec<Bookmark>,
}

impl BookmarksStore {
    pub fn load() -> Self {
        let p = bookmarks_path();
        let bookmarks = match std::fs::read_to_string(&p) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_else(|_| {
                eprintln!("! bookmarks: Could not parse {}", p.display());
                let _ = std::fs::remove_file(&p);
                Vec::new()
            }),
            Err(_) => Vec::new(),
        };
        BookmarksStore { bookmarks }
    }

    /// Add (or replace the bookmark for the same file).
    pub fn add(&mut self, b: Bookmark) {
        self.bookmarks.retain(|x| x.path != b.path);
        self.bookmarks.push(b);
    }

    pub fn save(&self) {
        let p = bookmarks_path();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Ok(s) = serde_json::to_string_pretty(&self.bookmarks) {
            let _ = std::fs::write(p, s);
        }
    }
}

fn recent_path() -> PathBuf {
    crate::prefs::data_dir().join("recent.json")
}

/// Recently opened files (most recent first). Replaces GTK's shared
/// RecentManager, which does not exist outside GNOME.
#[derive(Default)]
pub struct RecentFiles {
    pub files: Vec<String>,
}

impl RecentFiles {
    pub const MAX: usize = 10;

    pub fn load() -> Self {
        let files = std::fs::read_to_string(recent_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        RecentFiles { files }
    }

    pub fn add(&mut self, path: &std::path::Path) {
        let s = path.to_string_lossy().into_owned();
        self.files.retain(|f| f != &s);
        self.files.insert(0, s);
        self.files.truncate(Self::MAX);
        self.save();
    }

    pub fn clear(&mut self) {
        self.files.clear();
        self.save();
    }

    pub fn save(&self) {
        let p = recent_path();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Ok(s) = serde_json::to_string_pretty(&self.files) {
            let _ = std::fs::write(p, s);
        }
    }
}
