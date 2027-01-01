//! What MarkDuck remembers between launches, in one JSON file.

use std::{
    ffi::OsString,
    fs, io,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        mpsc::{self, Sender},
        Arc, Mutex, MutexGuard,
    },
    time::Duration,
};

use serde::{Deserialize, Serialize};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_POSITIONS: usize = 100;
const MAX_RECENT: usize = 10;
pub const SHOWN_RECENT: usize = 5;
const TEXT_SIZES: std::ops::RangeInclusive<u32> = 50..=300;
/// Scrolling saves often; the disk does not need to follow every step.
const WRITE_DELAY: Duration = Duration::from_millis(800);

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Position {
    pub line: u32,
    pub offset: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Editor {
    pub name: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct SavedPosition {
    path: String,
    #[serde(flatten)]
    position: Position,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Data {
    text_size: u32,
    /// Most recent first.
    recent: Vec<PathBuf>,
    /// Least recently used first.
    positions: Vec<SavedPosition>,
    editor: Option<Editor>,
    file_manager_offer_dismissed: bool,
    /// Look for updates.
    updates: bool,
    /// When that was last done with success, in seconds since 1970.
    update_checked: u64,
    found_update: Option<FoundUpdate>,
}

/// An update that waits for the reader's consent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct FoundUpdate {
    version: String,
    /// The version that found it. Any other one has to look for itself.
    by: String,
}

impl Default for Data {
    fn default() -> Self {
        Self {
            text_size: 100,
            recent: Vec::new(),
            positions: Vec::new(),
            editor: None,
            file_manager_offer_dismissed: false,
            updates: true,
            update_checked: 0,
            found_update: None,
        }
    }
}

impl Data {
    pub fn text_size(&self) -> u32 {
        self.text_size
    }

    pub fn set_text_size(&mut self, percent: u32) {
        self.text_size = percent.clamp(*TEXT_SIZES.start(), *TEXT_SIZES.end());
    }

    pub fn recent(&self) -> &[PathBuf] {
        &self.recent[..self.recent.len().min(SHOWN_RECENT)]
    }

    pub fn add_recent(&mut self, path: &Path) {
        // serde cannot write names that are not Unicode, and would refuse the whole file.
        if path.to_str().is_none() {
            return;
        }
        self.recent.retain(|other| other != path);
        self.recent.insert(0, path.to_path_buf());
        self.recent.truncate(MAX_RECENT);
    }

    pub fn clear_recent(&mut self) {
        self.recent.clear();
        self.positions.clear();
    }

    pub fn position(&self, path: &str) -> Option<Position> {
        self.positions
            .iter()
            .find(|saved| saved.path == path)
            .map(|saved| saved.position)
    }

    pub fn set_position(&mut self, path: &str, position: Position) {
        self.positions.retain(|saved| saved.path != path);
        self.positions.push(SavedPosition {
            path: path.to_owned(),
            position,
        });
        self.trim();
    }

    pub fn editor(&self) -> Option<&Editor> {
        self.editor.as_ref()
    }

    pub fn set_editor(&mut self, editor: Editor) {
        self.editor = Some(editor);
    }

    pub fn offer_dismissed(&self) -> bool {
        self.file_manager_offer_dismissed
    }

    pub fn dismiss_offer(&mut self) {
        self.file_manager_offer_dismissed = true;
    }

    pub fn updates(&self) -> bool {
        self.updates
    }

    pub fn set_updates(&mut self, on: bool) {
        self.updates = on;
        if on {
            // Who switches it on wants to know now.
            self.update_checked = 0;
        } else {
            self.found_update = None;
        }
    }

    pub fn update_checked(&self) -> u64 {
        self.update_checked
    }

    pub fn set_update_checked(&mut self, time: u64) {
        self.update_checked = time;
    }

    pub fn found_update(&self) -> Option<&str> {
        let found = self.found_update.as_ref()?;
        (found.by == VERSION).then_some(&found.version)
    }

    pub fn set_found_update(&mut self, version: Option<String>) {
        self.found_update = version.map(|version| FoundUpdate {
            version,
            by: VERSION.into(),
        });
    }

    fn trim(&mut self) {
        let extra = self.positions.len().saturating_sub(MAX_POSITIONS);
        self.positions.drain(..extra);
        self.recent.truncate(MAX_RECENT);
    }

    /// Someone may have edited the file by hand.
    fn sane(mut self) -> Self {
        self.set_text_size(self.text_size);
        self.trim();
        self
    }
}

struct Shared {
    path: Option<PathBuf>,
    data: Mutex<State>,
}

struct State {
    data: Data,
    dirty: bool,
}

pub struct Store {
    shared: Arc<Shared>,
    changed: Sender<()>,
}

impl Store {
    /// `None` keeps everything in memory, when the system names no folder for it.
    pub fn open(path: Option<PathBuf>) -> Self {
        let data = path.as_deref().map(load).unwrap_or_default();
        let shared = Arc::new(Shared {
            path,
            data: Mutex::new(State { data, dirty: false }),
        });
        let (changed, changes) = mpsc::channel();
        let writer = shared.clone();
        std::thread::spawn(move || {
            // Sleeps until something changes, then lets a burst of changes finish.
            while changes.recv().is_ok() {
                std::thread::sleep(WRITE_DELAY);
                while changes.try_recv().is_ok() {}
                writer.flush();
            }
        });
        Self { shared, changed }
    }

    pub fn read<T>(&self, read: impl FnOnce(&Data) -> T) -> T {
        read(&self.shared.lock().data)
    }

    /// Returns whether anything changed.
    pub fn change(&self, change: impl FnOnce(&mut Data)) -> bool {
        let mut state = self.shared.lock();
        let before = state.data.clone();
        change(&mut state.data);
        if state.data == before {
            return false;
        }
        state.dirty = true;
        let _ = self.changed.send(());
        true
    }

    pub fn flush(&self) {
        self.shared.flush();
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.data.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn flush(&self) {
        // Held while writing, so that two writers cannot swap their order.
        let mut state = self.lock();
        if !state.dirty {
            return;
        }
        state.dirty = false;
        if let (Some(path), Ok(json)) = (&self.path, serde_json::to_vec_pretty(&state.data)) {
            if let Err(error) = write_atomically(path, &json) {
                eprintln!("markduck: could not save {}: {error}", path.display());
            }
        }
    }
}

fn load(path: &Path) -> Data {
    let Ok(bytes) = fs::read(path) else {
        return Data::default();
    };
    match serde_json::from_slice::<Data>(&bytes) {
        Ok(data) => data.sane(),
        Err(_) => {
            // Kept for whoever wants to rescue something from it.
            let _ = fs::rename(path, with_suffix(path, ".bak"));
            Data::default()
        }
    }
}

/// The old content stays intact until the new one is complete on disk.
pub fn write_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary = with_suffix(path, &format!(".{}.tmp", std::process::id()));
    let result = (|| {
        let mut file = fs::File::create(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(suffix);
    name.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(line: u32) -> Position {
        Position { line, offset: 1.5 }
    }

    #[test]
    fn recent_files_are_unique_and_limited() {
        let mut data = Data::default();
        for n in 0..15 {
            data.add_recent(Path::new(&format!("/{n}.md")));
        }
        data.add_recent(Path::new("/12.md"));
        assert_eq!(data.recent.len(), MAX_RECENT);
        assert_eq!(data.recent().len(), SHOWN_RECENT);
        assert_eq!(data.recent()[0], Path::new("/12.md"));
        assert_eq!(data.recent()[1], Path::new("/14.md"));
        assert_eq!(data.recent()[3], Path::new("/11.md"));
    }

    #[test]
    fn positions_forget_the_least_recently_used() {
        let mut data = Data::default();
        for n in 0..MAX_POSITIONS as u32 {
            data.set_position(&format!("/{n}"), at(n));
        }
        data.set_position("/0", at(7));
        data.set_position("/new", at(1));
        assert_eq!(data.positions.len(), MAX_POSITIONS);
        assert_eq!(data.position("/0"), Some(at(7)));
        assert_eq!(data.position("/1"), None);
        assert_eq!(data.position("/2"), Some(at(2)));
    }

    #[test]
    fn clearing_recent_files_clears_positions() {
        let mut data = Data::default();
        data.add_recent(Path::new("/a"));
        data.set_position("/a", at(1));
        data.clear_recent();
        assert_eq!(data, Data::default());
    }

    #[test]
    fn survives_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deep/state.json");
        let store = Store::open(Some(path.clone()));
        assert!(store.change(|d| d.set_text_size(1000)));
        assert!(!store.change(|d| d.set_text_size(300)));
        store.change(|d| {
            d.add_recent(Path::new("/ä.md"));
            d.set_position("/ä.md", at(3));
            d.dismiss_offer();
        });
        store.flush();
        let again = Store::open(Some(path.clone()));
        again.read(|d| {
            assert_eq!(d.text_size(), 300);
            assert_eq!(d.recent(), [PathBuf::from("/ä.md")]);
            assert_eq!(d.position("/ä.md"), Some(at(3)));
            assert!(d.offer_dismissed());
        });
        let left: Vec<_> = fs::read_dir(path.parent().unwrap()).unwrap().collect();
        assert_eq!(left.len(), 1, "no temporary file stays behind");
    }

    #[test]
    fn a_found_update_is_forgotten_by_the_next_version() {
        let mut data = Data::default();
        assert!(data.updates());
        data.set_update_checked(5);
        data.set_found_update(Some("9.0.0".into()));
        assert_eq!(data.found_update(), Some("9.0.0"));
        data.found_update.as_mut().unwrap().by = "0.0.1".into();
        assert_eq!(data.found_update(), None);
        data.set_found_update(Some("9.0.0".into()));
        data.set_updates(false);
        assert_eq!(data.found_update(), None);
        data.set_updates(true);
        assert_eq!(data.update_checked(), 0);
    }

    #[test]
    fn writes_without_being_asked() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        let store = Store::open(Some(path.clone()));
        store.change(|d| d.set_text_size(120));
        std::thread::sleep(WRITE_DELAY + Duration::from_millis(400));
        assert!(fs::read_to_string(path).unwrap().contains("120"));
    }

    #[test]
    fn damaged_files_give_defaults_and_a_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        for bad in ["{\"textSize\":", "null", "{\"recent\": 5}"] {
            fs::write(&path, bad).unwrap();
            let store = Store::open(Some(path.clone()));
            store.read(|d| assert_eq!(*d, Data::default()));
            let backup = fs::read_to_string(dir.path().join("state.json.bak")).unwrap();
            assert_eq!(backup, bad);
        }
    }

    #[test]
    fn unknown_and_missing_fields_are_fine() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        fs::write(&path, r#"{"textSize": 7, "future": true}"#).unwrap();
        Store::open(Some(path)).read(|d| {
            assert_eq!(d.text_size(), 50);
            assert_eq!(d.recent().len(), 0);
        });
    }
}
