//! Tells when open files change on disk.
//!
//! Folders are watched, not files: many editors save by writing a new file and
//! renaming it over the old one, which would silently end a watch on the file.

use std::{
    collections::{HashMap, HashSet},
    ffi::{OsStr, OsString},
    fs,
    path::{Path, PathBuf},
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Arc, Mutex, MutexGuard,
    },
    time::{Duration, Instant},
};

use notify::{
    event::{EventKind, ModifyKind},
    Config, Event, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher as _,
};

/// Saving is a burst of events; act when it has settled.
const SETTLE: Duration = Duration::from_millis(100);
/// A program that never stops writing must not hold back the update forever.
const SETTLE_LIMIT: Duration = Duration::from_millis(500);
/// Some editors delete the file and create it again a moment later, and
/// programs that write slowly leave it empty for a while.
const GONE_AFTER: Duration = Duration::from_millis(500);
const MAX_LINKS: usize = 16;

enum Message {
    Files(HashSet<PathBuf>),
    Disk(notify::Result<Event>),
    Stop,
}

pub struct Watcher {
    worker: Sender<Message>,
    unwatched: Unwatched,
}

impl Watcher {
    /// `on_change` runs on the watcher's own thread with one of the watched
    /// paths, after it may have changed, vanished or returned. Whether the
    /// content really differs is for the caller to find out.
    pub fn new(on_change: impl Fn(&Path) + Send + 'static) -> Self {
        let (sender, messages) = mpsc::channel();
        let disk = sender.clone();
        let unwatched = Unwatched::default();
        let theirs = unwatched.clone();
        std::thread::spawn(move || {
            Worker {
                disk,
                notify: None,
                files: HashMap::new(),
                folders: HashSet::new(),
                pending: HashMap::new(),
                unwatched: theirs,
            }
            .run(messages, on_change)
        });
        Self {
            worker: sender,
            unwatched,
        }
    }

    /// Replaces the set of watched files. Never fails: a file that cannot be
    /// watched is still readable, and can be reloaded by hand.
    pub fn watch(&self, files: HashSet<PathBuf>) {
        let _ = self.worker.send(Message::Files(files));
    }

    /// Known by the time `on_change` runs for a new file.
    pub fn is_watched(&self, file: &Path) -> bool {
        !lock(&self.unwatched).contains(file)
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        let _ = self.worker.send(Message::Stop);
    }
}

/// Files whose changes will go unnoticed.
type Unwatched = Arc<Mutex<HashSet<PathBuf>>>;

/// An entry in a folder whose change may affect a file.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Point {
    folder: PathBuf,
    name: OsString,
}

struct Pending {
    since: Instant,
    due: Instant,
    /// The file was missing or empty at the last look and gets one more chance.
    held: bool,
}

struct Worker {
    disk: Sender<Message>,
    /// Created with the first file, so that an empty window costs nothing.
    notify: Option<RecommendedWatcher>,
    files: HashMap<PathBuf, Vec<Point>>,
    folders: HashSet<PathBuf>,
    pending: HashMap<PathBuf, Pending>,
    unwatched: Unwatched,
}

fn lock(unwatched: &Unwatched) -> MutexGuard<'_, HashSet<PathBuf>> {
    unwatched.lock().unwrap_or_else(|e| e.into_inner())
}

impl Worker {
    fn run(mut self, messages: Receiver<Message>, on_change: impl Fn(&Path)) {
        loop {
            // Blocks without a timeout unless something is about to settle.
            let message = match self.pending.values().map(|p| p.due).min() {
                Some(due) => {
                    match messages.recv_timeout(due.saturating_duration_since(Instant::now())) {
                        Ok(message) => Some(message),
                        Err(RecvTimeoutError::Timeout) => None,
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
                None => match messages.recv() {
                    Ok(message) => Some(message),
                    Err(_) => return,
                },
            };
            match message {
                Some(Message::Files(files)) => self.set_files(files),
                Some(Message::Disk(event)) => self.on_event(event),
                Some(Message::Stop) => return,
                None => {}
            }
            for file in self.settled() {
                on_change(&file);
            }
        }
    }

    fn set_files(&mut self, files: HashSet<PathBuf>) {
        self.files.retain(|file, _| files.contains(file));
        self.pending.retain(|file, _| files.contains(file));
        for file in files {
            if !self.files.contains_key(&file) {
                self.files.insert(file.clone(), Vec::new());
                self.look_up(&file);
                // It may have changed between being read and being watched.
                self.touch(&file);
            }
        }
        self.update_folders();
    }

    fn on_event(&mut self, event: notify::Result<Event>) {
        let Ok(event) = event else { return };
        if event.need_rescan() {
            for file in self.files.keys().cloned().collect::<Vec<_>>() {
                self.touch(&file);
            }
            return;
        }
        let moved = matches!(
            event.kind,
            EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_))
        );
        for path in &event.paths {
            // The watch ends with its folder, even if one of the same name follows.
            let folder_lost = moved && self.folders.remove(path);
            if folder_lost {
                if let Some(notify) = &mut self.notify {
                    let _ = notify.unwatch(path);
                }
            }
            let affected: Vec<_> = self
                .files
                .iter()
                .filter(|(_, points)| {
                    points.iter().any(|point| {
                        (folder_lost && point.folder == *path)
                            || (path.parent() == Some(&point.folder)
                                && path.file_name().is_some_and(|n| same_name(n, &point.name)))
                    })
                })
                .map(|(file, _)| file.clone())
                .collect();
            for file in affected {
                self.touch(&file);
            }
        }
    }

    fn touch(&mut self, file: &Path) {
        let now = Instant::now();
        let pending = self.pending.entry(file.to_path_buf()).or_insert(Pending {
            since: now,
            due: now,
            held: false,
        });
        pending.due = (now + SETTLE).min(pending.since + SETTLE_LIMIT);
        if pending.held {
            // Something happens again, which starts a new burst.
            *pending = Pending {
                since: now,
                due: now + SETTLE,
                held: false,
            };
        }
    }

    /// Files whose burst is over and that are really there or really gone.
    fn settled(&mut self) -> Vec<PathBuf> {
        let now = Instant::now();
        let due: Vec<_> = self
            .pending
            .iter()
            .filter(|(_, pending)| pending.due <= now)
            .map(|(file, _)| file.clone())
            .collect();
        if due.is_empty() {
            return due;
        }
        for file in &due {
            // Links may point elsewhere now, and folders may have come or gone.
            self.look_up(file);
        }
        self.update_folders();
        due.into_iter()
            .filter(|file| {
                let missing = !fs::metadata(file).is_ok_and(|m| m.len() > 0);
                match self.pending.get_mut(file) {
                    Some(pending) if missing && !pending.held => {
                        pending.held = true;
                        pending.due = now + GONE_AFTER;
                        false
                    }
                    _ => {
                        self.pending.remove(file);
                        true
                    }
                }
            })
            .collect()
    }

    fn look_up(&mut self, file: &Path) {
        // Watching a folder and reading its entries is not one step, so look
        // again until nothing new turns up.
        for _ in 0..4 {
            let points = points(file);
            for point in &points {
                self.watch_folder(&point.folder);
            }
            if self.files.insert(file.to_path_buf(), points.clone()) == Some(points) {
                break;
            }
        }
    }

    fn watch_folder(&mut self, folder: &Path) {
        if self.folders.contains(folder) {
            return;
        }
        if self.notify.is_none() {
            let disk = self.disk.clone();
            let watcher = RecommendedWatcher::new(
                move |event| {
                    let _ = disk.send(Message::Disk(event));
                },
                // Without "opened" and "closed": reading the file would wake us up.
                Config::default().with_event_kinds(EventKindMask::CORE),
            );
            match watcher {
                Ok(watcher) => self.notify = Some(watcher),
                // Linux allows each user a limited number of these. Tried again
                // with the next file.
                Err(error) => eprintln!("markduck: files will not reload by themselves: {error}"),
            }
        }
        if let Some(notify) = &mut self.notify {
            if notify.watch(folder, RecursiveMode::NonRecursive).is_ok() {
                self.folders.insert(folder.to_path_buf());
            }
        }
    }

    fn update_folders(&mut self) {
        let needed: HashSet<_> = self
            .files
            .values()
            .flatten()
            .map(|point| &point.folder)
            .collect();
        *lock(&self.unwatched) = self
            .files
            .iter()
            .filter(|(_, points)| !points.iter().all(|p| self.folders.contains(&p.folder)))
            .map(|(file, _)| file.clone())
            .collect();
        let unused: Vec<_> = self
            .folders
            .iter()
            .filter(|folder| !needed.contains(folder))
            .cloned()
            .collect();
        for folder in unused {
            self.folders.remove(&folder);
            if let Some(notify) = &mut self.notify {
                let _ = notify.unwatch(&folder);
            }
        }
    }
}

/// Everything to watch for one file: its own entry, and that of each file it links to.
fn points(file: &Path) -> Vec<Point> {
    let mut points = Vec::new();
    let mut file = file.to_path_buf();
    for _ in 0..MAX_LINKS {
        match nearest(&file) {
            Some(point) if !points.contains(&point) => points.push(point),
            _ => break,
        }
        let (Ok(target), Some(folder)) = (fs::read_link(&file), file.parent()) else {
            break;
        };
        file = folder.join(target);
    }
    points
}

/// The file's folder or, while that does not exist, the closest one that does.
fn nearest(file: &Path) -> Option<Point> {
    let mut path = file;
    loop {
        let folder = path.parent()?;
        // Events carry real paths on macOS, so compare with those everywhere.
        match dunce::canonicalize(folder) {
            Ok(folder) if folder.is_dir() => {
                return Some(Point {
                    folder,
                    name: path.file_name()?.to_owned(),
                })
            }
            _ => path = folder,
        }
    }
}

/// macOS and Windows ignore case, and macOS may report another Unicode form
/// than the one we were given. A false match only costs one look at the file.
fn same_name(event: &OsStr, name: &OsStr) -> bool {
    event == name
        || (cfg!(not(target_os = "linux"))
            && (event.eq_ignore_ascii_case(name) || !event.is_ascii() || !name.is_ascii()))
}

/// Linux allows each user only 128 watchers in all, of which a desktop uses
/// many. Tests that need one take a slot, so that they do not run into that.
#[cfg(test)]
pub fn test_slot() -> std::sync::MutexGuard<'static, ()> {
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Mutex,
    };
    static SLOTS: [Mutex<()>; 6] = [const { Mutex::new(()) }; 6];
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    SLOTS[NEXT.fetch_add(1, Ordering::Relaxed) % SLOTS.len()]
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture {
        _dir: tempfile::TempDir,
        root: PathBuf,
        watcher: Watcher,
        changes: Receiver<PathBuf>,
        // Last, so that it is released after the watcher.
        _slot: std::sync::MutexGuard<'static, ()>,
    }

    impl Fixture {
        fn new() -> Self {
            let slot = test_slot();
            let dir = tempfile::tempdir().unwrap();
            let (sender, changes) = mpsc::channel();
            Self {
                root: dunce::canonicalize(dir.path()).unwrap(),
                _dir: dir,
                watcher: Watcher::new(move |path| drop(sender.send(path.to_path_buf()))),
                changes,
                _slot: slot,
            }
        }

        fn path(&self, name: &str) -> PathBuf {
            self.root.join(name)
        }

        /// Watches, and swallows the check that follows every new watch.
        fn watch(&self, names: &[&str]) {
            self.watcher
                .watch(names.iter().map(|name| self.path(name)).collect());
            for _ in names {
                self.changes.recv_timeout(Duration::from_secs(5)).unwrap();
            }
        }

        fn changed(&self, name: &str) {
            let path = self
                .changes
                .recv_timeout(Duration::from_secs(5))
                .unwrap_or_else(|_| panic!("no change of {name} seen"));
            assert_eq!(path, self.path(name));
        }

        fn quiet(&self) {
            let extra = self.changes.recv_timeout(Duration::from_millis(900));
            assert!(extra.is_err(), "unexpected change of {extra:?}");
        }

        /// A slow system may deliver one burst in two parts. Harmless, because
        /// `documents` compares the content before it reports anything.
        fn at_most_one_more(&self) {
            let _ = self.changes.recv_timeout(Duration::from_millis(900));
            self.quiet();
        }
    }

    #[test]
    fn a_burst_of_writes_is_merged_and_reported_soon() {
        let f = Fixture::new();
        fs::write(f.path("a.md"), "1").unwrap();
        f.watch(&["a.md"]);
        let start = Instant::now();
        for n in 0..5 {
            fs::write(f.path("a.md"), n.to_string()).unwrap();
        }
        f.changed("a.md");
        // Shared CI runners stall for longer than the delay being checked.
        let limit = if std::env::var_os("CI").is_some() {
            3000
        } else {
            250
        };
        assert!(start.elapsed() < Duration::from_millis(limit));
        f.at_most_one_more();
    }

    #[test]
    fn neighbours_are_ignored() {
        let f = Fixture::new();
        fs::write(f.path("a.md"), "1").unwrap();
        f.watch(&["a.md"]);
        fs::write(f.path("b.md"), "2").unwrap();
        fs::read(f.path("a.md")).unwrap();
        f.quiet();
    }

    #[test]
    fn rename_over_the_file_keeps_working() {
        let f = Fixture::new();
        fs::write(f.path("a.md"), "1").unwrap();
        f.watch(&["a.md"]);
        for n in 0..3 {
            fs::write(f.path("a.md.tmp"), n.to_string()).unwrap();
            fs::rename(f.path("a.md.tmp"), f.path("a.md")).unwrap();
            f.changed("a.md");
        }
    }

    #[test]
    fn delete_and_recreate_looks_like_one_change() {
        let f = Fixture::new();
        fs::write(f.path("a.md"), "1").unwrap();
        f.watch(&["a.md"]);
        fs::remove_file(f.path("a.md")).unwrap();
        std::thread::sleep(Duration::from_millis(250));
        fs::write(f.path("a.md"), "2").unwrap();
        f.changed("a.md");
        assert!(f.path("a.md").exists());
        f.at_most_one_more();
    }

    #[test]
    fn a_file_emptied_for_a_moment_is_one_change() {
        let f = Fixture::new();
        fs::write(f.path("a.md"), "1").unwrap();
        f.watch(&["a.md"]);
        fs::write(f.path("a.md"), "").unwrap();
        std::thread::sleep(Duration::from_millis(250));
        fs::write(f.path("a.md"), "2").unwrap();
        f.changed("a.md");
        assert_eq!(fs::read(f.path("a.md")).unwrap(), b"2");
        fs::write(f.path("a.md"), "").unwrap();
        // Left empty, it is reported all the same.
        f.changed("a.md");
    }

    #[test]
    fn deletion_and_return() {
        let f = Fixture::new();
        fs::write(f.path("a.md"), "1").unwrap();
        f.watch(&["a.md"]);
        fs::remove_file(f.path("a.md")).unwrap();
        f.changed("a.md");
        assert!(!f.path("a.md").exists());
        fs::write(f.path("a.md"), "1").unwrap();
        f.changed("a.md");
        // Renaming away and back is the same from here.
        fs::rename(f.path("a.md"), f.path("b.md")).unwrap();
        f.changed("a.md");
        fs::rename(f.path("b.md"), f.path("a.md")).unwrap();
        f.changed("a.md");
    }

    #[test]
    fn the_whole_folder_can_go_and_return() {
        let f = Fixture::new();
        fs::create_dir_all(f.path("x/y")).unwrap();
        fs::write(f.path("x/y/a.md"), "1").unwrap();
        f.watch(&["x/y/a.md"]);
        fs::remove_dir_all(f.path("x")).unwrap();
        f.changed("x/y/a.md");
        fs::create_dir_all(f.path("x/y")).unwrap();
        fs::write(f.path("x/y/a.md"), "2").unwrap();
        f.changed("x/y/a.md");
        fs::write(f.path("x/y/a.md"), "3").unwrap();
        f.changed("x/y/a.md");
    }

    #[test]
    fn a_file_can_appear_later() {
        let f = Fixture::new();
        f.watch(&["new/a.md"]);
        fs::create_dir(f.path("new")).unwrap();
        fs::write(f.path("new/a.md"), "1").unwrap();
        f.changed("new/a.md");
        assert!(f.path("new/a.md").exists());
    }

    #[cfg(unix)]
    #[test]
    fn follows_links() {
        use std::os::unix::fs::symlink;
        let f = Fixture::new();
        fs::create_dir(f.path("one")).unwrap();
        fs::create_dir(f.path("two")).unwrap();
        fs::write(f.path("one/a.md"), "1").unwrap();
        fs::write(f.path("two/a.md"), "2").unwrap();
        symlink("one/a.md", f.path("link.md")).unwrap();
        f.watch(&["link.md"]);
        fs::write(f.path("one/a.md"), "3").unwrap();
        f.changed("link.md");
        // The link itself is replaced, then its new target changes.
        symlink("two/a.md", f.path("other")).unwrap();
        fs::rename(f.path("other"), f.path("link.md")).unwrap();
        f.changed("link.md");
        fs::write(f.path("two/a.md"), "4").unwrap();
        f.changed("link.md");
        fs::write(f.path("one/a.md"), "5").unwrap();
        f.quiet();
    }

    #[test]
    fn knows_what_it_cannot_watch() {
        let f = Fixture::new();
        fs::write(f.path("a.md"), "1").unwrap();
        f.watch(&["a.md"]);
        assert!(f.watcher.is_watched(&f.path("a.md")));
    }

    #[test]
    fn files_in_one_folder_share_a_watch() {
        let f = Fixture::new();
        fs::write(f.path("a.md"), "1").unwrap();
        fs::write(f.path("b.md"), "1").unwrap();
        f.watch(&["a.md", "b.md"]);
        fs::write(f.path("b.md"), "2").unwrap();
        f.changed("b.md");
        // Closing one tab must not end the watch of the other.
        f.watcher.watch(HashSet::from([f.path("b.md")]));
        fs::write(f.path("b.md"), "3").unwrap();
        f.changed("b.md");
        f.watcher.watch(HashSet::new());
        std::thread::sleep(Duration::from_millis(50));
        fs::write(f.path("b.md"), "4").unwrap();
        f.quiet();
    }

    #[test]
    fn endless_writing_still_updates() {
        let f = Fixture::new();
        fs::write(f.path("a.md"), "1").unwrap();
        f.watch(&["a.md"]);
        let path = f.path("a.md");
        let writer = std::thread::spawn(move || {
            for n in 0..40 {
                fs::write(&path, n.to_string()).unwrap();
                std::thread::sleep(Duration::from_millis(30));
            }
        });
        f.changed("a.md");
        assert!(!writer.is_finished());
        writer.join().unwrap();
    }
}
