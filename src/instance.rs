//! instance.rs - Only one Comix window (MComix #130): a second Comix hands
//! its file to the one already open and quits.
//!
//! The first Comix listens on a local TCP port (127.0.0.1 only) and writes
//! the port and a random token to a file in the data folder; a second Comix
//! sends "token\tpage\tpath\n". Requests without the token are ignored.

use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn lock_path() -> PathBuf {
    crate::prefs::data_dir().join("instance")
}

/// A file (and page) sent by another Comix; None asks only to show the
/// window.
pub type Request = Option<(PathBuf, i64)>;

fn random_token() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut s = String::new();
    for i in 0..2 {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u64(std::process::id() as u64 ^ i);
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
        s.push_str(&format!("{:016x}", h.finish()));
    }
    s
}

fn read_lock(p: &Path) -> Option<(u16, String)> {
    let s = std::fs::read_to_string(p).ok()?;
    let (port, token) = s.trim().split_once(' ')?;
    Some((port.parse().ok()?, token.to_string()))
}

/// Give <file> to the Comix already running. True if it took it (then
/// this process should quit).
pub fn send_to_running(file: Option<&Path>, page: i64) -> bool {
    send_with_lock(&lock_path(), file, page)
}

fn send_with_lock(lock: &Path, file: Option<&Path>, page: i64) -> bool {
    let Some((port, token)) = read_lock(lock) else { return false };
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_millis(400)) else { return false };
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    let path = file.map(|f| std::path::absolute(f).unwrap_or_else(|_| f.to_path_buf()).to_string_lossy().into_owned()).unwrap_or_default();
    if writeln!(s, "{token}\t{page}\t{path}").is_err() {
        return false;
    }
    // The running Comix answers "ok" once it has the request.
    let mut answer = String::new();
    BufReader::new(s).read_line(&mut answer).is_ok() && answer.trim() == "ok"
}

/// Start listening for other Comix processes. <deliver> is called (in a
/// background thread) with each request.
pub fn listen(deliver: impl Fn(Request) + Send + 'static) -> bool {
    listen_with_lock(lock_path(), deliver)
}

fn listen_with_lock(lock: PathBuf, deliver: impl Fn(Request) + Send + 'static) -> bool {
    let Ok(l) = TcpListener::bind(("127.0.0.1", 0)) else { return false };
    let Ok(port) = l.local_addr().map(|a| a.port()) else { return false };
    let token = random_token();
    if let Some(d) = lock.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if std::fs::write(&lock, format!("{port} {token}")).is_err() {
        return false;
    }
    let _ = OURS.set(token.clone());
    let _ = std::thread::Builder::new().name("comix-instance".into()).spawn(move || {
        for s in l.incoming().flatten() {
            let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
            let mut line = String::new();
            let mut r = BufReader::new(&s);
            if r.read_line(&mut line).is_err() {
                continue;
            }
            let mut it = line.trim_end_matches(['\r', '\n']).splitn(3, '\t');
            let (Some(t), Some(page), Some(path)) = (it.next(), it.next(), it.next()) else { continue };
            if t != token {
                continue;
            }
            let _ = (&s).write_all(b"ok\n");
            let page = page.parse().unwrap_or(1);
            deliver((!path.is_empty()).then(|| (PathBuf::from(path), page)));
        }
    });
    true
}

static OURS: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Forget the lock file when this Comix quits (only if it is still ours).
pub fn release() {
    let p = lock_path();
    if let (Some(t), Some((_, file_t))) = (OURS.get(), read_lock(&p)) {
        if *t == file_t {
            let _ = std::fs::remove_file(p);
        }
    }
}

#[cfg(test)]
mod t {
    use super::*;

    #[test]
    fn second_comix_hands_over_its_file() {
        let dir = tempfile::tempdir().unwrap();
        let lock = dir.path().join("instance");
        // Nobody listening: the second Comix must open its own window.
        assert!(!send_with_lock(&lock, Some(Path::new("a.cbz")), 1));
        let (tx, rx) = crossbeam_channel::unbounded();
        assert!(listen_with_lock(lock.clone(), move |r| {
            let _ = tx.send(r);
        }));
        let book = dir.path().join("Ñandú 1.cbz");
        assert!(send_with_lock(&lock, Some(&book), 7));
        let got = rx.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(got, Some((std::path::absolute(&book).unwrap(), 7)));
        assert!(send_with_lock(&lock, None, 1));
        assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), None);
        // A wrong token is ignored.
        let (port, _) = read_lock(&lock).unwrap();
        std::fs::write(&lock, format!("{port} mala")).unwrap();
        assert!(!send_with_lock(&lock, Some(&book), 1));
    }
}
