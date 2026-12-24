//! filehandler.rs - File handler: keeps track of images, pages, caches and
//! reads files. Pages are indexed from 1 in the public API (like Comix).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

use crate::archive::{self, ArchiveType, Extracted};
use crate::i18n::{pyfmt, tr};
use crate::imageops::{self, Decoded};
use crate::prefs::Prefs;

static MISSING_PNG: &[u8] = include_bytes!("../assets/icons/tango22/image-missing-32.png");

/// Where the bytes of a page/comment live.
#[derive(Clone, Debug)]
pub enum Entry {
    Disk(PathBuf),
    InArchive(String),
}

impl Entry {
    pub fn name(&self) -> String {
        match self {
            Entry::Disk(p) => p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
            Entry::InArchive(n) => n.rsplit('/').next().unwrap_or(n).to_string(),
        }
    }
}

/// Byte source shared with background threads.
pub struct Source {
    pub entries: Vec<Entry>,
    pub comments: Vec<Entry>,
    /// ComicInfo.xml of the archive, if it has one.
    pub comicinfo: Option<Entry>,
    pub extracted: Option<Arc<Extracted>>,
}

impl Source {
    pub fn bytes(&self, e: &Entry) -> Option<Arc<Vec<u8>>> {
        match e {
            Entry::Disk(p) => std::fs::read(p).ok().map(Arc::new),
            Entry::InArchive(n) => self.extracted.as_ref()?.wait(n),
        }
    }
    pub fn page_bytes(&self, index: usize) -> Option<Arc<Vec<u8>>> {
        self.bytes(self.entries.get(index)?)
    }
}

enum Slot {
    Loading,
    Ready(Arc<Decoded>),
}

/// Decoded-page cache; decoding can happen in background threads.
pub struct PageCache {
    slots: Mutex<HashMap<usize, Slot>>,
    cond: Condvar,
    source: Arc<Source>,
}

impl PageCache {
    fn new(source: Arc<Source>) -> Arc<Self> {
        Arc::new(PageCache { slots: Mutex::new(HashMap::new()), cond: Condvar::new(), source })
    }

    /// Return the decoded page <index> (0-based), decoding it if needed.
    pub fn get(&self, index: usize) -> Arc<Decoded> {
        {
            let mut g = self.slots.lock().unwrap();
            loop {
                match g.get(&index) {
                    Some(Slot::Ready(d)) => return d.clone(),
                    Some(Slot::Loading) => g = self.cond.wait(g).unwrap(),
                    None => {
                        g.insert(index, Slot::Loading);
                        break;
                    }
                }
            }
        }
        let d = Arc::new(self.decode(index));
        let mut g = self.slots.lock().unwrap();
        g.insert(index, Slot::Ready(d.clone()));
        self.cond.notify_all();
        d
    }

    pub fn is_ready(&self, index: usize) -> bool {
        matches!(self.slots.lock().unwrap().get(&index), Some(Slot::Ready(_)))
    }

    fn decode(&self, index: usize) -> Decoded {
        self.source
            .page_bytes(index)
            .and_then(|b| imageops::decode(&b))
            .unwrap_or_else(missing_image)
    }

    /// Keep only <wanted> pages and start decoding missing ones in the
    /// background (the original did this synchronously after each draw).
    fn retain_and_prefetch(self: &Arc<Self>, wanted: &[usize]) {
        let keep: HashSet<usize> = wanted.iter().copied().collect();
        let mut to_load = Vec::new();
        {
            let mut g = self.slots.lock().unwrap();
            g.retain(|k, v| keep.contains(k) || matches!(v, Slot::Loading));
            for &w in wanted {
                if !g.contains_key(&w) {
                    to_load.push(w);
                }
            }
        }
        for w in to_load {
            let me = self.clone();
            let _ = std::thread::Builder::new().name("comix-decode".into()).spawn(move || {
                me.get(w);
            });
        }
    }
}

pub fn missing_image() -> Decoded {
    imageops::decode(MISSING_PNG).unwrap_or_else(|| Decoded::still(image::RgbaImage::from_pixel(32, 32, image::Rgba([128, 128, 128, 255]))))
}

/// Result of a page flip.
#[derive(Debug, PartialEq)]
pub enum Nav {
    /// A new page is current.
    Changed,
    /// Nothing happened.
    Same,
    /// The next/previous archive in the directory should be opened at
    /// the given page (<= 0 means last page).
    OpenFile(PathBuf, i64),
}

pub struct FileHandler {
    pub file_loaded: bool,
    pub archive_type: Option<ArchiveType>,
    base_path: Option<PathBuf>,
    current: usize,
    source: Arc<Source>,
    cache: Arc<PageCache>,
    /// Incremented every time a file is opened/closed (thumbnail threads use it).
    pub generation: u64,
}

impl Default for FileHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl FileHandler {
    pub fn new() -> Self {
        let source = Arc::new(Source { entries: vec![], comments: vec![], comicinfo: None, extracted: None });
        FileHandler {
            file_loaded: false,
            archive_type: None,
            base_path: None,
            current: 0,
            cache: PageCache::new(source.clone()),
            source,
            generation: 0,
        }
    }

    pub fn source(&self) -> Arc<Source> {
        self.source.clone()
    }

    pub fn cache(&self) -> Arc<PageCache> {
        self.cache.clone()
    }

    /// Open the file at <path>. If <start_page> is non-positive the last
    /// page is shown. Returns Err(message for the statusbar) on failure.
    pub fn open_file(&mut self, path: &Path, start_page: i64, is_double_page: bool, prefs: &Prefs) -> Result<(), String> {
        // A later volume of a split archive opens the whole archive.
        let first = archive::first_volume(path);
        let path = first.as_path();
        let shown = path.display().to_string();
        if path.is_dir() {
            return Err(pyfmt(&tr("Could not open %s: Is a directory."), &[&shown], &[]));
        }
        if !path.is_file() {
            return Err(pyfmt(&tr("Could not open %s: No such file."), &[&shown], &[]));
        }
        if std::fs::File::open(path).is_err() {
            return Err(pyfmt(&tr("Could not open %s: Permission denied."), &[&shown], &[]));
        }
        let atype = archive::archive_mime_type(path);
        if atype.is_none() && !is_image_file(path) {
            return Err(pyfmt(&tr("Could not open %s: Unknown file type."), &[&shown], &[]));
        }
        self.close_file();
        self.archive_type = atype;

        let entries;
        let mut comments = Vec::new();
        let mut extracted = None;
        let mut comicinfo = None;
        let current;
        if let Some(t) = atype {
            self.base_path = Some(path.to_path_buf());
            let files = match archive::list_files(path, t) {
                Ok(f) => f,
                Err(e) => {
                    self.archive_type = None;
                    self.base_path = None;
                    return Err(format!("{}: {}", shown, e));
                }
            };
            let mut images: Vec<String> = files.iter().filter(|f| archive::is_image_name(f)).cloned().collect();
            let mut cmts: Vec<String> = files
                .iter()
                .filter(|f| archive::has_ext(f, &prefs.comment_extensions))
                .cloned()
                .collect();
            if prefs.archive_sort_literal {
                images.sort();
                cmts.sort();
            } else {
                archive::alphanumeric_sort(&mut images);
                archive::alphanumeric_sort(&mut cmts);
            }
            if let Some(first) = images.first() {
                if let Err(e) = archive::check_password(path, t, first) {
                    self.archive_type = None;
                    self.base_path = None;
                    return Err(e);
                }
            }
            let n = images.len() as i64;
            let mut cur = if start_page <= 0 {
                if is_double_page { n - 2 } else { n - 1 }
            } else {
                start_page - 1
            };
            cur = cur.max(0).min((n - 1).max(0));
            current = cur as usize;

            // Extraction priority: the pages around the start page first.
            let depth: i64 = if is_double_page { 2 } else { 1 };
            let mut order: Vec<String> = Vec::new();
            let mut seen = HashSet::new();
            let mut prio: Vec<i64> = (cur..cur + depth * 2).collect();
            prio.extend(((cur - depth)..cur).rev());
            for p in prio {
                if p >= 0 && p < n && seen.insert(p as usize) {
                    order.push(images[p as usize].clone());
                }
            }
            for (i, name) in images.iter().enumerate() {
                if !seen.contains(&i) {
                    order.push(name.clone());
                }
            }
            order.extend(cmts.iter().cloned());
            if let Some(ci) = files.iter().find(|f| crate::comicinfo::is_comicinfo_name(f)) {
                order.push(ci.clone());
                comicinfo = Some(Entry::InArchive(ci.clone()));
            }
            extracted = Some(archive::extract(path, t, order));
            entries = images.into_iter().map(Entry::InArchive).collect();
            comments = cmts.into_iter().map(Entry::InArchive).collect();
        } else {
            let dir = path.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
            self.base_path = Some(dir.clone());
            let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
                .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| is_image_file(p)).collect())
                .unwrap_or_default();
            sort_files(&mut files, prefs);
            let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
            let target = canon(path);
            current = files.iter().position(|f| canon(f) == target).unwrap_or(0);
            entries = files.into_iter().map(Entry::Disk).collect();
        }

        self.source = Arc::new(Source { entries, comments, comicinfo, extracted });
        self.cache = PageCache::new(self.source.clone());
        self.current = current;
        self.generation += 1;
        if self.source.entries.is_empty() {
            self.file_loaded = false;
            let name = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            return Err(pyfmt(&tr("No images in '%s'"), &[&name], &[]));
        }
        self.file_loaded = true;
        Ok(())
    }

    /// Run tasks for "closing" the currently opened file.
    pub fn close_file(&mut self) {
        if let Some(ex) = &self.source.extracted {
            ex.stop();
        }
        self.file_loaded = false;
        self.archive_type = None;
        self.base_path = None;
        self.current = 0;
        self.source = Arc::new(Source { entries: vec![], comments: vec![], comicinfo: None, extracted: None });
        self.cache = PageCache::new(self.source.clone());
        self.generation += 1;
    }

    pub fn cleanup(&mut self) {
        self.close_file();
    }

    pub fn get_number_of_pages(&self) -> usize {
        self.source.entries.len()
    }

    pub fn get_current_page(&self) -> usize {
        self.current + 1
    }

    pub fn current_index(&self) -> usize {
        self.current
    }

    pub fn get_number_of_comments(&self) -> usize {
        self.source.comments.len()
    }

    pub fn get_comment_name(&self, num: usize) -> String {
        self.source.comments.get(num - 1).map(|e| e.name()).unwrap_or_default()
    }

    pub fn get_comment_entry_name(&self, num: usize) -> String {
        match self.source.comments.get(num - 1) {
            Some(Entry::InArchive(n)) => n.clone(),
            Some(e) => e.name(),
            None => String::new(),
        }
    }

    pub fn get_comment_bytes(&self, num: usize) -> Option<Arc<Vec<u8>>> {
        self.source.bytes(self.source.comments.get(num - 1)?)
    }

    /// The ComicInfo.xml of the open archive, read and parsed.
    pub fn comic_info(&self) -> Option<crate::comicinfo::ComicInfo> {
        let e = self.source.comicinfo.as_ref()?;
        crate::comicinfo::parse(&self.source.bytes(e)?)
    }

    pub fn entries(&self) -> &[Entry] {
        &self.source.entries
    }

    /// Decoded page <page> (1-based).
    pub fn get_page(&self, page: usize) -> Arc<Decoded> {
        self.cache.get(page.saturating_sub(1))
    }

    pub fn page_bytes(&self, page: usize) -> Option<Arc<Vec<u8>>> {
        self.source.page_bytes(page.saturating_sub(1))
    }

    /// Return True if the current state warrants virtual double page mode
    /// (double page mode on, the preference set, and one of the two pages
    /// is wider than tall).
    pub fn get_virtual_double_page(&self, is_double_page: bool, prefs: &Prefs) -> bool {
        if !is_double_page || !self.file_loaded || self.get_current_page() == self.get_number_of_pages() {
            return false;
        }
        // The cover (first page) can be shown alone, as in a printed book.
        if prefs.show_first_page_alone && self.current == 0 {
            return true;
        }
        if !prefs.no_double_page_for_wide_images {
            return false;
        }
        let p1 = self.cache.get(self.current);
        if p1.img.width() > p1.img.height() {
            return true;
        }
        let p2 = self.cache.get(self.current + 1);
        p2.img.width() > p2.img.height()
    }

    fn forward_step(&self, displayed_double: bool, prefs: &Prefs) -> usize {
        if displayed_double && prefs.double_step_in_double_page_mode { 2 } else { 1 }
    }

    fn backward_step(&self, is_double_page: bool, prefs: &Prefs) -> usize {
        if is_double_page && prefs.double_step_in_double_page_mode { 2 } else { 1 }
    }

    pub fn next_page(&mut self, displayed_double: bool, prefs: &Prefs) -> Nav {
        if !self.file_loaded {
            return Nav::Same;
        }
        let old = self.get_current_page();
        let viewed = if displayed_double { 2 } else { 1 };
        if old + viewed > self.get_number_of_pages() {
            if prefs.auto_open_next_archive && self.archive_type.is_some() {
                if let Some(p) = self.neighbour_archive(true, prefs) {
                    return Nav::OpenFile(p, 1);
                }
            }
            if prefs.auto_open_next_directory {
                if let n @ Nav::OpenFile(..) = self.next_directory(true, prefs) {
                    return n;
                }
            }
            return Nav::Same;
        }
        self.current += self.forward_step(displayed_double, prefs);
        if old != self.get_current_page() { Nav::Changed } else { Nav::Same }
    }

    pub fn previous_page(&mut self, is_double_page: bool, prefs: &Prefs) -> Nav {
        if !self.file_loaded {
            return Nav::Same;
        }
        if self.get_current_page() == 1 {
            if prefs.auto_open_next_archive && self.archive_type.is_some() {
                if let Some(p) = self.neighbour_archive(false, prefs) {
                    return Nav::OpenFile(p, 0);
                }
            }
            if prefs.auto_open_next_directory {
                if let n @ Nav::OpenFile(..) = self.next_directory(false, prefs) {
                    return n;
                }
            }
            return Nav::Same;
        }
        let old = self.get_current_page();
        let step = self.backward_step(is_double_page, prefs).min(self.current);
        self.current -= step;
        if step == 2 && self.get_virtual_double_page(is_double_page, prefs) {
            self.current += 1;
        }
        if old != self.get_current_page() { Nav::Changed } else { Nav::Same }
    }

    pub fn first_page(&mut self) -> bool {
        if !self.file_loaded {
            return false;
        }
        let old = self.current;
        self.current = 0;
        old != self.current
    }

    pub fn last_page(&mut self, is_double_page: bool, prefs: &Prefs) -> bool {
        if !self.file_loaded {
            return false;
        }
        let old = self.current;
        let n = self.get_number_of_pages();
        let offset = (if is_double_page { 2 } else { 1 }).min(n);
        self.current = n - offset;
        if offset == 2 && self.get_virtual_double_page(is_double_page, prefs) {
            self.current += 1;
        }
        old != self.current
    }

    pub fn set_page(&mut self, page: usize) -> bool {
        if page == 0 || page > self.get_number_of_pages() {
            return false;
        }
        let old = self.current;
        self.current = page - 1;
        old != self.current
    }

    pub fn is_last_page(&self, displayed_double: bool) -> bool {
        if displayed_double {
            self.get_current_page() + 1 >= self.get_number_of_pages()
        } else {
            self.get_current_page() == self.get_number_of_pages()
        }
    }

    /// Keep the current page(s) and (if caching) the neighbours decoded.
    pub fn do_cacheing(&self, is_double_page: bool, displayed_double: bool, prefs: &Prefs) {
        if !self.file_loaded {
            return;
        }
        let mut first = self.current as i64;
        let mut last = first + 1;
        if is_double_page {
            last += 1;
        }
        if prefs.cache {
            first -= self.backward_step(is_double_page, prefs) as i64;
            last += self.forward_step(displayed_double, prefs) as i64;
        }
        let first = first.max(0) as usize;
        let last = (last.max(0) as usize).min(self.get_number_of_pages());
        let wanted: Vec<usize> = (first..last).collect();
        self.cache.retain_and_prefetch(&wanted);
    }

    /// Keep these pages (0-based) decoded and start decoding the missing
    /// ones (continuous mode).
    pub fn keep_decoded(&self, wanted: &[usize]) {
        if self.file_loaded {
            self.cache.retain_and_prefetch(wanted);
        }
    }

    pub fn get_pretty_current_filename(&self) -> String {
        let Some(base) = &self.base_path else { return String::new() };
        let bn = base.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| base.display().to_string());
        if self.archive_type.is_some() {
            bn
        } else {
            let img = self.source.entries.get(self.current).map(|e| e.name()).unwrap_or_default();
            format!("{}/{}", bn, img)
        }
    }

    pub fn get_path_to_base(&self) -> Option<PathBuf> {
        self.base_path.clone()
    }

    /// Full path to the archive, or to the currently viewed image.
    pub fn get_real_path(&self) -> Option<PathBuf> {
        if self.archive_type.is_some() {
            return self.base_path.clone();
        }
        match self.source.entries.get(self.current) {
            Some(Entry::Disk(p)) => Some(p.clone()),
            _ => None,
        }
    }

    /// Display name of page <page> (archive member or file name).
    pub fn get_page_name(&self, page: usize) -> String {
        match self.source.entries.get(page.saturating_sub(1)) {
            Some(Entry::InArchive(n)) => n.clone(),
            Some(e) => e.name(),
            None => String::new(),
        }
    }

    pub fn get_page_entry(&self, page: usize) -> Option<Entry> {
        self.source.entries.get(page.saturating_sub(1)).cloned()
    }

    /// The previous/next archive in the same directory, in the file order
    /// of the preferences.
    fn neighbour_archive(&self, next: bool, prefs: &Prefs) -> Option<PathBuf> {
        let base = self.base_path.as_ref()?;
        let dir = base.parent()?;
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file()).collect();
        sort_files(&mut files, prefs);
        let idx = files.iter().position(|f| f.file_name() == base.file_name())?;
        if next {
            files[idx + 1..].iter().find(|f| archive::archive_mime_type(f).is_some()).cloned()
        } else {
            files[..idx].iter().rev().find(|f| archive::archive_mime_type(f).is_some()).cloned()
        }
    }

    /// Open the previous/next archive of the directory ("Go" menu).
    pub fn next_archive(&self, next: bool, prefs: &Prefs) -> Nav {
        if self.archive_type.is_none() {
            return Nav::Same;
        }
        match self.neighbour_archive(next, prefs) {
            Some(p) => Nav::OpenFile(p, 1),
            None => Nav::Same,
        }
    }

    /// Directory holding the current archive or image.
    fn current_dir(&self) -> Option<PathBuf> {
        let base = self.base_path.as_ref()?;
        if self.archive_type.is_some() { base.parent().map(Path::to_path_buf) } else { Some(base.clone()) }
    }

    /// Open the first book or image of the next sibling directory, or the
    /// last one of the previous directory (at its last page).
    pub fn next_directory(&self, next: bool, prefs: &Prefs) -> Nav {
        let Some(cur) = self.current_dir() else { return Nav::Same };
        let Some(parent) = cur.parent() else { return Nav::Same };
        let mut dirs: Vec<PathBuf> = match std::fs::read_dir(parent) {
            Ok(rd) => rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect(),
            Err(_) => return Nav::Same,
        };
        dirs.sort_by(|a, b| archive::alphanumeric_cmp(&file_name(a), &file_name(b)));
        if prefs.sort_descending {
            dirs.reverse();
        }
        let Some(idx) = dirs.iter().position(|d| d.file_name() == cur.file_name()) else { return Nav::Same };
        let candidates: Vec<&PathBuf> = if next { dirs[idx + 1..].iter().collect() } else { dirs[..idx].iter().rev().collect() };
        for d in candidates {
            let mut files: Vec<PathBuf> = std::fs::read_dir(d)
                .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| archive::archive_mime_type(p).is_some() || is_image_file(p)).collect())
                .unwrap_or_default();
            sort_files(&mut files, prefs);
            let pick = if next { files.first() } else { files.last() };
            if let Some(p) = pick {
                return Nav::OpenFile(p.clone(), if next { 1 } else { 0 });
            }
        }
        Nav::Same
    }

    /// Move <n> pages forwards (or backwards when negative), stopping at
    /// the first and last page. Returns true if the page changed.
    pub fn skip_pages(&mut self, n: i64) -> bool {
        if !self.file_loaded {
            return false;
        }
        let old = self.current;
        let last = self.get_number_of_pages().saturating_sub(1) as i64;
        self.current = (self.current as i64 + n).clamp(0, last) as usize;
        old != self.current
    }
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Sort files by name (natural order), size or modification date, as the
/// preferences say.
pub fn sort_files(v: &mut [PathBuf], prefs: &Prefs) {
    match prefs.sort_by {
        // Ties go in natural name order.
        crate::prefs::SORT_SIZE => {
            let size = |p: &PathBuf| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
            v.sort_by(|a, b| size(a).cmp(&size(b)).then_with(|| archive::alphanumeric_cmp(&file_name(a), &file_name(b))))
        }
        crate::prefs::SORT_MODIFIED => {
            let time = |p: &PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
            v.sort_by(|a, b| time(a).cmp(&time(b)).then_with(|| archive::alphanumeric_cmp(&file_name(a), &file_name(b))))
        }
        _ => v.sort_by(|a, b| archive::alphanumeric_cmp(&file_name(a), &file_name(b))),
    }
    if prefs.sort_descending {
        v.reverse();
    }
}

/// True if the file at <path> is an image Comix can read.
pub fn is_image_file(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    let name = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    if archive::is_image_name(&name) {
        return true;
    }
    // Fall back to sniffing the content (files without a known extension).
    let mut head = [0u8; 32];
    use std::io::Read;
    if let Ok(mut f) = std::fs::File::open(path) {
        if let Ok(n) = f.read(&mut head) {
            return image::guess_format(&head[..n]).is_ok() || imageops::is_jxl(&head[..n]);
        }
    }
    false
}
