//! library.rs - Comic book library backend using sqlite (same schema as
//! Comix 4: tables Book, Collection, Contain).

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};

use crate::archive;
use crate::i18n::tr;
use crate::thumbnail;

pub const COLLECTION_ALL: i64 = -1;

pub fn db_path() -> PathBuf {
    crate::prefs::data_dir().join("library.db")
}

pub fn cover_dir() -> PathBuf {
    crate::prefs::data_dir().join("library_covers")
}

pub struct LibraryBackend {
    con: Connection,
}

impl LibraryBackend {
    pub fn open() -> rusqlite::Result<Self> {
        let p = db_path();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        Self::open_at(&p)
    }

    pub fn open_at(path: &Path) -> rusqlite::Result<Self> {
        let con = Connection::open(path)?;
        let me = LibraryBackend { con };
        if !me.table_exists("Book")? {
            me.con.execute(
                "create table book (
                    id integer primary key,
                    name text,
                    path text unique,
                    pages integer,
                    format integer,
                    size integer,
                    added date default current_date)",
                [],
            )?;
        }
        if !me.table_exists("Collection")? {
            me.con.execute(
                "create table collection (
                    id integer primary key,
                    name text unique,
                    supercollection integer)",
                [],
            )?;
        }
        if !me.table_exists("Contain")? {
            me.con.execute(
                "create table contain (
                    collection integer not null,
                    book integer not null,
                    primary key (collection, book))",
                [],
            )?;
        }
        Ok(me)
    }

    fn table_exists(&self, name: &str) -> rusqlite::Result<bool> {
        let mut st = self.con.prepare(&format!("pragma table_info({})", name))?;
        let mut rows = st.query([])?;
        Ok(rows.next()?.is_some())
    }

    fn ids(&self, sql: &str, p: &[&dyn rusqlite::ToSql]) -> Vec<i64> {
        let Ok(mut st) = self.con.prepare(sql) else { return vec![] };
        st.query_map(p, |r| r.get::<_, i64>(0))
            .map(|it| it.filter_map(|x| x.ok()).collect())
            .unwrap_or_default()
    }

    /// All books in <collection> (None = all books), optionally filtered by
    /// a case-insensitive substring of the path.
    pub fn get_books_in_collection(&self, collection: Option<i64>, filter: Option<&str>) -> Vec<i64> {
        let like = filter.map(|f| format!("%{}%", f));
        match (collection, like) {
            (None, None) => self.ids("select id from Book order by path", &[]),
            (None, Some(l)) => self.ids("select id from Book where path like ? order by path", &[&l]),
            (Some(c), None) => self.ids(
                "select id from Book where id in (select book from Contain where collection = ?) order by path",
                &[&c],
            ),
            (Some(c), Some(l)) => self.ids(
                "select id from Book where id in (select book from Contain where collection = ?) and path like ? order by path",
                &[&c, &l],
            ),
        }
    }

    fn book_str(&self, col: &str, book: i64) -> Option<String> {
        self.con
            .query_row(&format!("select {} from Book where id = ?", col), [book], |r| r.get::<_, String>(0))
            .optional()
            .ok()
            .flatten()
    }

    fn book_int(&self, col: &str, book: i64) -> Option<i64> {
        self.con
            .query_row(&format!("select {} from Book where id = ?", col), [book], |r| r.get::<_, i64>(0))
            .optional()
            .ok()
            .flatten()
    }

    pub fn get_book_path(&self, book: i64) -> Option<String> {
        self.book_str("cast(path as text)", book)
    }
    pub fn get_book_name(&self, book: i64) -> Option<String> {
        self.book_str("cast(name as text)", book)
    }
    pub fn get_book_pages(&self, book: i64) -> Option<i64> {
        self.book_int("pages", book)
    }
    pub fn get_book_format(&self, book: i64) -> Option<i64> {
        self.book_int("format", book)
    }
    pub fn get_book_size(&self, book: i64) -> Option<i64> {
        self.book_int("size", book)
    }

    /// Thumbnail of the cover of <book> (created and stored if needed).
    pub fn get_book_cover(&self, book: i64) -> Option<image::RgbaImage> {
        let path = self.get_book_path(book)?;
        thumbnail::get_thumbnail(Path::new(&path), true, &cover_dir())
    }

    pub fn get_collections_in_collection(&self, collection: Option<i64>) -> Vec<i64> {
        match collection {
            None => self.ids("select id from Collection where supercollection isnull order by name", &[]),
            Some(c) => self.ids("select id from Collection where supercollection = ? order by name", &[&c]),
        }
    }

    pub fn get_all_collections(&self) -> Vec<i64> {
        self.ids("select id from Collection order by name", &[])
    }

    pub fn get_collection_name(&self, collection: i64) -> Option<String> {
        self.con
            .query_row("select cast(name as text) from Collection where id = ?", [collection], |r| r.get::<_, String>(0))
            .optional()
            .ok()
            .flatten()
    }

    pub fn get_collection_by_name(&self, name: &str) -> Option<i64> {
        self.con
            .query_row("select id from Collection where name = ?", [name], |r| r.get::<_, i64>(0))
            .optional()
            .ok()
            .flatten()
    }

    pub fn get_supercollection(&self, collection: i64) -> Option<i64> {
        self.con
            .query_row("select supercollection from Collection where id = ?", [collection], |r| r.get::<_, Option<i64>>(0))
            .optional()
            .ok()
            .flatten()
            .flatten()
    }

    /// Add the archive at <path> to the library (and to <collection>).
    /// Returns true if the book was added (or was already there).
    pub fn add_book(&self, path: &Path, collection: Option<i64>) -> bool {
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let name = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let Some((format, pages, size)) = archive::get_archive_info(&path) else { return false };
        let _ = thumbnail::get_thumbnail(&path, true, &cover_dir());
        let ps = path.to_string_lossy().into_owned();
        let old: Option<i64> = self
            .con
            .query_row("select id from Book where path = ?", [&ps], |r| r.get(0))
            .optional()
            .ok()
            .flatten();
        let res = if old.is_some() {
            self.con.execute(
                "update Book set name = ?, pages = ?, format = ?, size = ? where path = ?",
                params![name, pages as i64, format.to_int(), size as i64, ps],
            )
        } else {
            self.con.execute(
                "insert into Book (name, path, pages, format, size) values (?, ?, ?, ?, ?)",
                params![name, ps, pages as i64, format.to_int(), size as i64],
            )
        };
        if res.is_err() {
            eprintln!("! Could not add book {} to the library", ps);
            return false;
        }
        if let Some(c) = collection {
            if let Ok(book) = self.con.query_row("select id from Book where path = ?", [&ps], |r| r.get::<_, i64>(0)) {
                self.add_book_to_collection(book, c);
            }
        }
        true
    }

    pub fn add_collection(&self, name: &str) -> bool {
        self.con.execute("insert into Collection (name) values (?)", [name]).is_ok()
    }

    pub fn add_book_to_collection(&self, book: i64, collection: i64) {
        let _ = self.con.execute("insert into Contain (collection, book) values (?, ?)", params![collection, book]);
    }

    /// Put <sub> into <sup>, or in the root if <sup> is None.
    pub fn add_collection_to_collection(&self, sub: i64, sup: Option<i64>) {
        match sup {
            None => {
                let _ = self.con.execute("update Collection set supercollection = NULL where id = ?", [sub]);
            }
            Some(s) => {
                // No cycles: <s> must not be <sub> or inside <sub>.
                let mut cur = Some(s);
                while let Some(c) = cur {
                    if c == sub {
                        return;
                    }
                    cur = self.get_supercollection(c);
                }
                let _ = self.con.execute("update Collection set supercollection = ? where id = ?", params![s, sub]);
            }
        }
    }

    pub fn rename_collection(&self, collection: i64, name: &str) -> bool {
        self.con.execute("update Collection set name = ? where id = ?", params![name, collection]).is_ok()
    }

    pub fn duplicate_collection(&self, collection: i64) -> bool {
        let Some(name) = self.get_collection_name(collection) else { return false };
        let suffix = tr("(Copy)");
        let mut copy_name = format!("{} {}", name, suffix);
        while self.get_collection_by_name(&copy_name).is_some() {
            copy_name = format!("{} {}", copy_name, suffix);
        }
        if !self.add_collection(&copy_name) {
            return false;
        }
        let Some(copy) = self.get_collection_by_name(&copy_name) else { return false };
        self.con
            .execute(
                "insert or ignore into Contain (collection, book) select ?, book from Contain where collection = ?",
                params![copy, collection],
            )
            .is_ok()
    }

    pub fn remove_book(&self, book: i64) {
        if let Some(path) = self.get_book_path(book) {
            thumbnail::delete_thumbnail(Path::new(&path), &cover_dir());
        }
        let _ = self.con.execute("delete from Book where id = ?", [book]);
        let _ = self.con.execute("delete from Contain where book = ?", [book]);
    }

    pub fn remove_collection(&self, collection: i64) {
        let _ = self.con.execute("delete from Collection where id = ?", [collection]);
        let _ = self.con.execute("delete from Contain where collection = ?", [collection]);
        let _ = self.con.execute("update Collection set supercollection = NULL where supercollection = ?", [collection]);
    }

    pub fn remove_book_from_collection(&self, book: i64, collection: i64) {
        let _ = self.con.execute("delete from Contain where book = ? and collection = ?", params![book, collection]);
    }

    /// True if <a> is <b> or an ancestor of <b>.
    pub fn is_ancestor_or_self(&self, a: i64, b: i64) -> bool {
        let mut cur = Some(b);
        while let Some(c) = cur {
            if c == a {
                return true;
            }
            cur = self.get_supercollection(c);
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn collections() {
        let dir = tempfile::tempdir().unwrap();
        let lib = LibraryBackend::open_at(&dir.path().join("l.db")).unwrap();
        assert!(lib.add_collection("A"));
        assert!(!lib.add_collection("A"));
        assert!(lib.add_collection("B"));
        let a = lib.get_collection_by_name("A").unwrap();
        let b = lib.get_collection_by_name("B").unwrap();
        lib.add_collection_to_collection(b, Some(a));
        assert_eq!(lib.get_supercollection(b), Some(a));
        lib.add_collection_to_collection(a, Some(b)); // cycle refused
        assert_eq!(lib.get_supercollection(a), None);
        assert_eq!(lib.get_collections_in_collection(None), vec![a]);
        assert!(lib.duplicate_collection(a));
        assert_eq!(lib.get_all_collections().len(), 3);
        lib.remove_collection(a);
        assert_eq!(lib.get_supercollection(b), None);
    }
}
