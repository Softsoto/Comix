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
    /// The reader's own note (MComix #138).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

impl Bookmark {
    /// Menu label: "name, (page / numpages)", then the note if any.
    pub fn label(&self) -> String {
        let l = format!("{}, ({} / {})", self.name, self.page, self.numpages);
        let n = self.note.lines().next().unwrap_or("").trim();
        if n.is_empty() {
            l
        } else {
            let short: String = n.chars().take(40).collect();
            format!("{l} — {short}{}", if n.chars().count() > 40 { "…" } else { "" })
        }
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
                eprintln!("! bookmarks: Could not parse {}, kept as .bak", p.display());
                crate::prefs::backup_corrupt(&p);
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

fn reading_path() -> PathBuf {
    crate::prefs::data_dir().join("reading.json")
}

/// Where the reader left each book: archive path -> (page, number of pages).
#[derive(Default)]
pub struct ReadingLog {
    pub pages: std::collections::BTreeMap<String, (usize, usize)>,
}

impl ReadingLog {
    /// How many books are remembered.
    pub const MAX: usize = 500;

    pub fn load() -> Self {
        let pages = std::fs::read_to_string(reading_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        ReadingLog { pages }
    }

    /// Page to continue <path> at, if it was left before its last page.
    pub fn resume_page(&self, path: &std::path::Path) -> Option<usize> {
        let (page, total) = *self.pages.get(path.to_string_lossy().as_ref())?;
        (page > 1 && page < total).then_some(page)
    }

    pub fn set(&mut self, path: &std::path::Path, page: usize, total: usize) {
        self.pages.insert(path.to_string_lossy().into_owned(), (page, total));
        // Forget books that no longer exist when the list gets long.
        if self.pages.len() > Self::MAX {
            self.pages.retain(|p, _| std::path::Path::new(p).exists());
        }
    }

    pub fn save(&self) {
        let p = reading_path();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Ok(s) = serde_json::to_string(&self.pages) {
            let _ = std::fs::write(p, s);
        }
    }
}
