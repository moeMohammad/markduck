//! The open tabs: loading, rendering and keeping up with the disk.
//!
//! Nothing here knows about windows, so all of it can be tested.

use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, Weak},
    time::{Duration, Instant},
};

use markduck_core::{Heading, RenderOptions, Rendered};
use serde::Serialize;

use crate::{images, paths, store::Position, timing, watcher::Watcher};

pub type TabId = u32;

/// Above this, the user is asked first.
const LARGE: u64 = 20 * 1024 * 1024;
/// How long the UI's first question may wait for a file. A dead network drive
/// must not keep the window empty; the file then follows as an event.
const READY_LIMIT: Duration = Duration::from_secs(5);
/// How long it may wait for the tabs behind the first one.
const OTHERS_LIMIT: Duration = Duration::from_millis(300);
/// Deeply nested documents need more stack than a pool thread has.
const RENDER_STACK: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ProblemKind {
    Missing,
    Unreadable,
    Large,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub kind: ProblemKind,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub tab: TabId,
    pub path: String,
    pub name: String,
    pub folder: String,
    pub revision: u64,
    pub html: String,
    pub outline: Vec<Heading>,
    pub title: Option<String>,
    pub remote_images: usize,
    pub remote_allowed: bool,
    pub has_math: bool,
    pub has_mermaid: bool,
    pub notices: Vec<String>,
    pub problem: Option<Problem>,
    pub gone: bool,
    /// Filled in by `ipc`, which knows the store.
    pub position: Option<Position>,
    pub fragment: Option<String>,
    /// What the store files this document under.
    #[serde(skip)]
    pub key: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Opened { tab: TabId, activate: bool },
    Updated { tab: TabId },
    Missing { tab: TabId },
    Activated { tab: TabId },
}

/// Files to open, in tab order.
#[derive(Debug, Default)]
pub struct Request {
    pub paths: Vec<PathBuf>,
    /// Shows the first of them. Off for links opened in a background tab; a
    /// file that already has a tab is shown in any case.
    pub activate: bool,
    /// Heading to show in the first one, with prefix.
    pub fragment: Option<String>,
}

enum Content {
    Loading,
    Problem(Problem),
    Text {
        /// Kept to notice real changes, and to render again after the file is gone.
        bytes: Arc<Vec<u8>>,
        /// Handed to the UI once and then dropped, as the page holds it from there on.
        rendered: Option<Box<Rendered>>,
    },
}

struct Tab {
    id: TabId,
    /// Tabs of one request are announced in their order.
    request: u64,
    path: PathBuf,
    key: PathBuf,
    revision: u64,
    content: Content,
    /// Documents that may load remote images, until the tab closes.
    remote_allowed: HashSet<PathBuf>,
    /// Documents that the user opened despite their size.
    large_allowed: HashSet<PathBuf>,
    gone: bool,
    /// Changes on disk will not be noticed, which the reader should know.
    unwatched: bool,
    fragment: Option<String>,
    activate: bool,
    announced: bool,
}

/// What is still on its way.
enum Busy {
    First,
    Others,
    No,
}

#[derive(Default)]
struct State {
    tabs: Vec<Tab>,
    last_tab: TabId,
    last_revision: u64,
    last_request: u64,
    /// Requests whose tabs do not exist yet.
    opening: usize,
    ui_ready: bool,
    active: Option<TabId>,
    /// Every path the UI has been given, by the text it was given.
    known: HashMap<String, PathBuf>,
}

pub struct Documents {
    state: Mutex<State>,
    progress: Condvar,
    listener: OnceLock<Box<dyn Fn(Event) + Send + Sync>>,
    watcher: Watcher,
}

impl Documents {
    pub fn new() -> Arc<Self> {
        Arc::new_cyclic(|this: &Weak<Self>| {
            let this = this.clone();
            Self {
                state: Mutex::default(),
                progress: Condvar::new(),
                listener: OnceLock::new(),
                watcher: Watcher::new(move |path| {
                    if let Some(documents) = this.upgrade() {
                        documents.changed_on_disk(path);
                    }
                }),
            }
        })
    }

    /// Events only flow after `ready`, so this may be set some time after `new`.
    pub fn listen(&self, listener: impl Fn(Event) + Send + Sync + 'static) {
        let _ = self.listener.set(Box::new(listener));
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn send(&self, events: Vec<Event>) {
        if let Some(listener) = self.listener.get() {
            events.into_iter().for_each(listener);
        }
    }

    // --- Opening ---------------------------------------------------------

    /// Every way to open a file ends here. Returns at once.
    pub fn open(self: &Arc<Self>, request: Request) {
        if request.paths.is_empty() {
            return;
        }
        // Counted before the thread runs, so that `ready` knows to wait for it.
        self.lock().opening += 1;
        let this = self.clone();
        std::thread::spawn(move || {
            let tabs = this.create_tabs(request);
            this.load_all(&tabs);
        });
    }

    /// Makes a tab for each file that has none, and shows the first file.
    fn create_tabs(&self, request: Request) -> Vec<TabId> {
        // Looks at the disk, so not under the lock.
        let paths: Vec<_> = request
            .paths
            .into_iter()
            .map(|path| (paths::key(&path), path))
            .collect();
        let mut events = Vec::new();
        let mut load = Vec::new();
        {
            let mut state = self.lock();
            state.last_request += 1;
            for (index, (key, path)) in paths.into_iter().enumerate() {
                let activate = request.activate && index == 0;
                let fragment = request.fragment.clone().filter(|_| index == 0);
                if let Some(tab) = state.tabs.iter_mut().find(|tab| tab.key == key) {
                    if tab.gone || matches!(tab.content, Content::Problem(_)) {
                        load.push(tab.id);
                    }
                    // Also for a link meant for a background tab: otherwise
                    // the click would seem to do nothing.
                    if index == 0 && tab.announced {
                        events.push(Event::Activated { tab: tab.id });
                    } else if index == 0 {
                        tab.activate = true;
                    }
                    continue;
                }
                state.last_tab += 1;
                let tab = Tab {
                    id: state.last_tab,
                    request: state.last_request,
                    path,
                    key,
                    revision: 0,
                    content: Content::Loading,
                    remote_allowed: HashSet::new(),
                    large_allowed: HashSet::new(),
                    gone: false,
                    unwatched: false,
                    fragment,
                    activate,
                    announced: false,
                };
                load.push(tab.id);
                state.tabs.push(tab);
            }
            state.opening -= 1;
        }
        self.progress.notify_all();
        self.send(events);
        load
    }

    fn load_all(&self, tabs: &[TabId]) {
        let workers = std::thread::available_parallelism().map_or(2, |n| n.get());
        for tabs in tabs.chunks(workers) {
            std::thread::scope(|scope| {
                for &tab in tabs {
                    scope.spawn(move || {
                        self.load_from_disk(tab);
                    });
                }
            });
        }
        self.watch();
    }

    fn load_from_disk(&self, id: TabId) {
        let Some(job) = self.start(id) else { return };
        let was_announced = job.announced;
        let content = job.load();
        if !self.finish(job, content) {
            return;
        }
        if id == 1 {
            timing::mark("rendered");
        }
        if was_announced {
            self.send(vec![Event::Updated { tab: id }]);
        } else {
            self.announce();
        }
    }

    /// Tells the UI about loaded tabs, keeping the order within a request.
    fn announce(&self) {
        let mut events = Vec::new();
        {
            let mut state = self.lock();
            if state.ui_ready {
                for tab in state.announceable() {
                    events.push(Event::Opened {
                        tab: tab.id,
                        activate: std::mem::take(&mut tab.activate),
                    });
                }
            }
        }
        self.progress.notify_all();
        self.send(events);
    }

    /// The UI is there: returns what has been opened so far, and the tab to
    /// show. Later tabs are announced through events. A second call means that
    /// the page was loaded again, and gets everything once more.
    pub fn ready(&self) -> (Vec<Document>, Option<TabId>) {
        let start = Instant::now();
        let mut state = self.lock();
        loop {
            let limit = match state.busy() {
                Busy::First => READY_LIMIT,
                Busy::Others => OTHERS_LIMIT,
                Busy::No => break,
            };
            let left = limit.saturating_sub(start.elapsed());
            if left.is_zero() {
                break;
            }
            state = self
                .progress
                .wait_timeout(state, left)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
        state.ui_ready = true;
        let mut active = state.active;
        for tab in &mut state.tabs {
            tab.announced = false;
        }
        let mut tabs = Vec::new();
        for tab in state.announceable() {
            if std::mem::take(&mut tab.activate) {
                active = Some(tab.id);
            }
            tabs.push(tab.id);
        }
        drop(state);
        let documents: Vec<_> = tabs.iter().filter_map(|&tab| self.document(tab)).collect();
        (documents, active.or(tabs.first().copied()))
    }

    // --- What the UI asks for --------------------------------------------

    pub fn document(&self, id: TabId) -> Option<Document> {
        loop {
            {
                let mut state = self.lock();
                let State { tabs, known, .. } = &mut *state;
                let tab = tabs.iter_mut().find(|tab| tab.id == id)?;
                if let Some(document) = tab.deliver() {
                    known.insert(document.path.clone(), tab.path.clone());
                    return Some(document);
                }
            }
            // Delivered before, so it has to be rendered again.
            let job = self.start(id)?;
            self.render_again(job);
        }
    }

    /// Reads the file again, whatever the watcher thinks.
    pub fn reload(&self, id: TabId, force: bool) -> Option<Document> {
        if force {
            let mut state = self.lock();
            let tab = state.tab(id)?;
            tab.large_allowed.insert(tab.key.clone());
        }
        let job = self.start(id)?;
        let content = job.load();
        self.finish(job, content);
        self.document(id)
    }

    pub fn allow_remote_images(&self, id: TabId) -> Option<Document> {
        {
            let mut state = self.lock();
            let tab = state.tab(id)?;
            tab.remote_allowed.insert(tab.key.clone());
        }
        let job = self.start(id)?;
        self.render_again(job);
        self.document(id)
    }

    /// Shows another document in the tab.
    pub fn show(&self, id: TabId, path: &Path, fragment: Option<String>) -> Option<Document> {
        let key = paths::key(path);
        {
            let mut state = self.lock();
            let tab = state.tab(id)?;
            tab.path = path.to_path_buf();
            tab.key = key;
            tab.gone = false;
            tab.unwatched = false;
            tab.content = Content::Loading;
            tab.fragment = fragment;
        }
        let job = self.start(id)?;
        let content = job.load();
        self.finish(job, content);
        self.watch();
        self.document(id)
    }

    pub fn close(&self, id: TabId) {
        {
            let mut state = self.lock();
            state.tabs.retain(|tab| tab.id != id);
            if state.active == Some(id) {
                state.active = None;
            }
        }
        // A closed tab may have been the one that `ready` waits for.
        self.progress.notify_all();
        self.watch();
    }

    pub fn set_active(&self, tab: Option<TabId>) {
        self.lock().active = tab;
    }

    /// The page died, most likely of the document it was showing. Takes that out
    /// so that the others can return. `false` if it had been taken out already.
    #[cfg_attr(windows, allow(dead_code))]
    pub fn blame_active(&self) -> bool {
        let mut state = self.lock();
        let id = state.active.or(state.tabs.first().map(|tab| tab.id));
        let Some(tab) = id.and_then(|id| state.tab(id)) else {
            return false;
        };
        if matches!(tab.content, Content::Problem(_)) {
            return false;
        }
        tab.content = Content::Problem(Problem {
            kind: ProblemKind::Unreadable,
            message: format!(
                "“{}” needs more memory or time than there is.",
                paths::name(&tab.path)
            ),
        });
        true
    }

    pub fn is_active(&self, tab: TabId) -> bool {
        self.lock().active == Some(tab)
    }

    pub fn active_path(&self) -> Option<PathBuf> {
        let mut state = self.lock();
        let active = state.active?;
        state.tab(active).map(|tab| tab.path.clone())
    }

    /// The tab's path, if its text could be read.
    pub fn readable(&self, id: TabId) -> Option<PathBuf> {
        let mut state = self.lock();
        let tab = state.tab(id)?;
        matches!(tab.content, Content::Text { .. }).then(|| tab.path.clone())
    }

    pub fn path(&self, id: TabId) -> Option<PathBuf> {
        self.lock().tab(id).map(|tab| tab.path.clone())
    }

    /// The file of every tab, the active one first, as that is the one a launch shows.
    pub fn open_files(&self) -> Vec<PathBuf> {
        let state = self.lock();
        let (mut files, rest): (Vec<_>, Vec<_>) = state
            .tabs
            .iter()
            .partition(|tab| state.active == Some(tab.id));
        files.extend(rest);
        files.into_iter().map(|tab| tab.path.clone()).collect()
    }

    pub fn key(&self, id: TabId) -> Option<PathBuf> {
        self.lock().tab(id).map(|tab| tab.key.clone())
    }

    /// Lets the UI name this path from now on.
    pub fn hand_out(&self, path: &Path) -> String {
        let text = paths::display(path);
        self.lock().known.insert(text.clone(), path.to_path_buf());
        text
    }

    /// The path behind a name that the UI was given before, and only then.
    pub fn handed_out(&self, text: &str) -> Option<PathBuf> {
        self.lock().known.get(text).cloned()
    }

    // --- The disk --------------------------------------------------------

    fn watch(&self) {
        let files = self
            .lock()
            .tabs
            .iter()
            .map(|tab| tab.path.clone())
            .collect();
        self.watcher.watch(files);
    }

    fn changed_on_disk(&self, path: &Path) {
        let tabs: Vec<_> = self
            .lock()
            .tabs
            .iter()
            .filter(|tab| tab.path == path && !matches!(tab.content, Content::Loading))
            .map(|tab| tab.id)
            .collect();
        for id in tabs {
            let mut event = self.check(id);
            let unwatched = !self.watcher.is_watched(path);
            if let Some(tab) = self.lock().tab(id) {
                if std::mem::replace(&mut tab.unwatched, unwatched) != unwatched {
                    event = event.or(Some(Event::Updated { tab: id }));
                }
            }
            // The UI does not know about a tab before it was announced.
            let announced = self.lock().tab(id).is_some_and(|tab| tab.announced);
            self.send(event.into_iter().filter(|_| announced).collect());
        }
    }

    /// Compares a tab with the disk and tells what the UI should know.
    fn check(&self, id: TabId) -> Option<Event> {
        let job = self.start(id)?;
        let read = read(&job.path, job.large_allowed);
        {
            let mut state = self.lock();
            let tab = state.tab(id).filter(|tab| tab.path == job.path)?;
            match (&read, &tab.content) {
                (Ok(new), Content::Text { bytes, .. }) if new == &**bytes => {
                    let returned = std::mem::take(&mut tab.gone);
                    return returned.then_some(Event::Updated { tab: id });
                }
                (Err(problem), Content::Text { .. }) => match problem.kind {
                    ProblemKind::Missing => {
                        let first = !std::mem::replace(&mut tab.gone, true);
                        return first.then_some(Event::Missing { tab: id });
                    }
                    // Mid-save, or locked for a moment. What is shown is better than an error.
                    ProblemKind::Unreadable => return None,
                    ProblemKind::Large => {}
                },
                (Err(problem), Content::Problem(shown)) if problem == shown => return None,
                _ => {}
            }
        }
        let content = job.content(read);
        self.finish(job, content)
            .then_some(Event::Updated { tab: id })
    }

    // --- Rendering, outside the lock --------------------------------------

    /// Takes down what a render needs. Whoever starts last wins, see `finish`.
    fn start(&self, id: TabId) -> Option<Job> {
        let mut state = self.lock();
        state.last_revision += 1;
        let revision = state.last_revision;
        let tab = state.tab(id)?;
        Some(Job {
            tab: id,
            revision,
            path: tab.path.clone(),
            remote_allowed: tab.remote_allowed.contains(&tab.key),
            large_allowed: tab.large_allowed.contains(&tab.key),
            announced: tab.announced,
            bytes: match &tab.content {
                Content::Text { bytes, .. } => Some(bytes.clone()),
                _ => None,
            },
        })
    }

    /// Uses the text from the last look at the disk, if there was one.
    fn render_again(&self, job: Job) {
        match job.bytes.clone() {
            Some(bytes) => {
                let content = job.render(bytes);
                self.put(job, content);
            }
            None => {
                let content = job.load();
                self.finish(job, content);
            }
        }
    }

    /// Takes over what was found on disk. Returns whether it was wanted, see `put`.
    fn finish(&self, job: Job, content: Content) -> bool {
        let missing = matches!(&content, Content::Problem(p) if p.kind == ProblemKind::Missing);
        let id = job.tab;
        if missing && job.bytes.is_some() {
            // The last good text is worth more than the news that the file is gone.
            let mut state = self.lock();
            let tab = state.tab(id).filter(|tab| tab.path == job.path);
            return tab.map(|tab| tab.gone = true).is_some();
        }
        let revision = job.revision;
        if !self.put(job, content) {
            return false;
        }
        if let Some(tab) = self.lock().tab(id).filter(|tab| tab.revision == revision) {
            tab.gone = false;
        }
        true
    }

    /// Returns whether the result was wanted: the tab may have been closed,
    /// moved on to another document, or got a newer version in the meantime.
    fn put(&self, job: Job, content: Content) -> bool {
        let mut state = self.lock();
        match state.tab(job.tab) {
            Some(tab) if tab.revision <= job.revision && tab.path == job.path => {
                tab.revision = job.revision;
                tab.content = content;
                true
            }
            _ => false,
        }
    }
}

impl State {
    fn tab(&mut self, id: TabId) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|tab| tab.id == id)
    }

    fn busy(&self) -> Busy {
        let loading = |tab: &Tab| matches!(tab.content, Content::Loading);
        let first = self.tabs.iter().find(|tab| tab.activate);
        if self.opening > 0 || first.or(self.tabs.first()).is_some_and(loading) {
            Busy::First
        } else if self.tabs.iter().any(loading) {
            Busy::Others
        } else {
            Busy::No
        }
    }

    /// Loaded tabs that the UI does not know, each after the earlier ones of
    /// its request. Marks them as known.
    fn announceable(&mut self) -> impl Iterator<Item = &mut Tab> {
        let mut blocked = HashSet::new();
        self.tabs.iter_mut().filter_map(move |tab| {
            if tab.announced {
                return None;
            }
            if matches!(tab.content, Content::Loading) {
                blocked.insert(tab.request);
            }
            if blocked.contains(&tab.request) {
                return None;
            }
            tab.announced = true;
            Some(tab)
        })
    }
}

impl Tab {
    /// `None` when the text was delivered before and must be rendered again.
    fn deliver(&mut self) -> Option<Document> {
        let (rendered, problem) = match &mut self.content {
            Content::Loading => return None,
            Content::Problem(problem) => (Rendered::default(), Some(problem.clone())),
            Content::Text { rendered, .. } => (*rendered.take()?, None),
        };
        let mut notices = rendered.notices;
        if self.unwatched && problem.is_none() {
            let key = if cfg!(target_os = "macos") {
                "Cmd"
            } else {
                "Ctrl"
            };
            notices.push(format!(
                "Changes to this file will not appear by themselves. Press {key}+R to reload."
            ));
        }
        Some(Document {
            tab: self.id,
            path: paths::display(&self.path),
            name: paths::name(&self.path),
            folder: paths::folder(&self.path),
            revision: self.revision,
            html: rendered.html,
            outline: rendered.outline,
            title: rendered.title,
            remote_images: rendered.remote_images,
            remote_allowed: self.remote_allowed.contains(&self.key),
            has_math: rendered.has_math,
            has_mermaid: rendered.has_mermaid,
            notices,
            problem,
            gone: self.gone,
            position: None,
            // Only the visit that asked for a heading jumps there, not the next reload.
            fragment: self.fragment.take(),
            key: self.key.clone(),
        })
    }
}

/// One render, with everything it needs from the tab.
struct Job {
    tab: TabId,
    revision: u64,
    path: PathBuf,
    remote_allowed: bool,
    large_allowed: bool,
    announced: bool,
    bytes: Option<Arc<Vec<u8>>>,
}

impl Job {
    fn load(&self) -> Content {
        self.content(read(&self.path, self.large_allowed))
    }

    fn content(&self, read: Result<Vec<u8>, Problem>) -> Content {
        match read {
            Ok(bytes) => self.render(Arc::new(bytes)),
            Err(problem) => Content::Problem(problem),
        }
    }

    fn render(&self, bytes: Arc<Vec<u8>>) -> Content {
        let render = || {
            let resolve = |target: &str| images::url(self.tab, &self.path, target);
            let options = RenderOptions {
                allow_remote_images: self.remote_allowed,
                resolve_image: Some(&resolve),
            };
            markduck_core::render(&bytes, &options)
        };
        // A thread of its own also contains a panic in the parser.
        let rendered = std::thread::scope(|scope| {
            std::thread::Builder::new()
                .stack_size(RENDER_STACK)
                .spawn_scoped(scope, render)
                .ok()?
                .join()
                .ok()
        });
        match rendered {
            Some(rendered) => Content::Text {
                bytes,
                rendered: Some(Box::new(rendered)),
            },
            None => Content::Problem(Problem {
                kind: ProblemKind::Unreadable,
                message: format!("“{}” could not be displayed.", paths::name(&self.path)),
            }),
        }
    }
}

fn read(path: &Path, large_allowed: bool) -> Result<Vec<u8>, Problem> {
    let name = paths::name(path);
    let problem = |kind, message| Err(Problem { kind, message });
    let unreadable = |message| problem(ProblemKind::Unreadable, message);
    let failed = |error: io::Error| match error.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => {
            problem(ProblemKind::Missing, format!("“{name}” does not exist."))
        }
        io::ErrorKind::PermissionDenied => {
            unreadable(format!("You do not have permission to read “{name}”."))
        }
        _ => unreadable(format!("“{name}” could not be read: {error}.")),
    };

    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(error) => return failed(error),
    };
    if metadata.is_dir() {
        return unreadable(format!("“{name}” is a folder, not a file."));
    }
    // Reading a pipe or a device could wait forever.
    if !metadata.is_file() {
        return unreadable(format!("“{name}” is not an ordinary file."));
    }
    if metadata.len() > LARGE && !large_allowed {
        return problem(
            ProblemKind::Large,
            format!(
                "“{name}” is {} MB, which may take a while to open.",
                metadata.len() / (1024 * 1024)
            ),
        );
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    match File::open(path).and_then(|mut file| file.read_to_end(&mut bytes)) {
        Ok(_) if is_binary(&bytes) => unreadable(format!("“{name}” is not a text file.")),
        Ok(_) => Ok(bytes),
        Err(error) => failed(error),
    }
}

/// Text has no zero bytes, except UTF-16, which must start with a mark to be recognised.
fn is_binary(bytes: &[u8]) -> bool {
    let marked = bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]);
    !marked && bytes[..bytes.len().min(8192)].contains(&0)
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{self, Receiver};

    use super::*;

    struct Fixture {
        _dir: tempfile::TempDir,
        root: PathBuf,
        documents: Arc<Documents>,
        events: Receiver<Event>,
        _slot: MutexGuard<'static, ()>,
    }

    impl Fixture {
        fn new() -> Self {
            let slot = crate::watcher::test_slot();
            let dir = tempfile::tempdir().unwrap();
            let documents = Documents::new();
            let (sender, events) = mpsc::channel();
            let sender = Mutex::new(sender);
            documents.listen(move |event| {
                let _ = sender.lock().unwrap().send(event);
            });
            Self {
                root: dunce::canonicalize(dir.path()).unwrap(),
                _dir: dir,
                documents,
                events,
                _slot: slot,
            }
        }

        fn write(&self, name: &str, text: &str) -> PathBuf {
            let path = self.root.join(name);
            fs::write(&path, text).unwrap();
            path
        }

        fn open(&self, names: &[&str]) {
            self.documents.open(Request {
                paths: names.iter().map(|name| self.root.join(name)).collect(),
                activate: true,
                fragment: None,
            });
        }

        fn event(&self) -> Event {
            self.events.recv_timeout(Duration::from_secs(5)).unwrap()
        }

        fn quiet(&self) {
            let extra = self.events.recv_timeout(Duration::from_millis(900));
            assert!(extra.is_err(), "unexpected {extra:?}");
        }
    }

    fn names(documents: &[Document]) -> Vec<&str> {
        documents.iter().map(|d| d.name.as_str()).collect()
    }

    #[test]
    fn a_document_that_kills_the_page_is_taken_out_once() {
        let f = Fixture::new();
        f.write("a.md", "# A");
        f.write("b.md", "# B");
        f.open(&["a.md", "b.md"]);
        let (documents, _) = f.documents.ready();
        f.documents.set_active(Some(documents[1].tab));
        assert!(f.documents.blame_active());
        let (again, active) = f.documents.ready();
        assert!(again[0].problem.is_none() && !again[0].html.is_empty());
        assert!(again[1].problem.is_some());
        assert_eq!(active, Some(again[1].tab));
        // Otherwise a page that cannot start at all would be loaded forever.
        assert!(!f.documents.blame_active());
        let retried = f.documents.reload(again[1].tab, false).unwrap();
        assert!(retried.problem.is_none());
    }

    #[test]
    fn ready_returns_what_was_opened_before() {
        let f = Fixture::new();
        f.write("a.md", "# A");
        f.write("b.md", "# B");
        f.open(&["a.md", "b.md", "a.md", "none.md"]);
        let (documents, active) = f.documents.ready();
        assert_eq!(names(&documents), ["a.md", "b.md", "none.md"]);
        assert_eq!(active, Some(documents[0].tab));
        assert!(documents[0].problem.is_none());
        let problem = documents[2].problem.as_ref().unwrap();
        assert_eq!(problem.kind, ProblemKind::Missing);
        assert_eq!(problem.message, "“none.md” does not exist.");
        f.quiet();
    }

    #[test]
    fn ready_without_files() {
        let f = Fixture::new();
        let (documents, active) = f.documents.ready();
        assert!(documents.is_empty() && active.is_none());
    }

    #[test]
    fn later_files_arrive_as_events() {
        let f = Fixture::new();
        f.write("a.md", "a");
        f.write("b.md", "b");
        f.documents.ready();
        f.open(&["b.md", "a.md"]);
        let (first, second) = (f.event(), f.event());
        assert!(matches!(first, Event::Opened { activate: true, .. }));
        assert!(matches!(
            second,
            Event::Opened {
                activate: false,
                ..
            }
        ));
        let Event::Opened { tab, .. } = first else {
            unreachable!()
        };
        assert_eq!(f.documents.document(tab).unwrap().name, "b.md");
        // Already open, so only switched to.
        f.open(&["b.md"]);
        assert_eq!(f.event(), Event::Activated { tab });
        f.documents.open(Request {
            paths: vec![f.root.join("b.md")],
            activate: false,
            fragment: None,
        });
        assert_eq!(f.event(), Event::Activated { tab });
    }

    #[test]
    fn folders_and_binaries_are_explained() {
        let f = Fixture::new();
        fs::create_dir(f.root.join("docs")).unwrap();
        fs::write(f.root.join("x.png"), b"\x89PNG\0\0").unwrap();
        f.open(&["docs", "x.png"]);
        let (documents, _) = f.documents.ready();
        let message = |n: usize| documents[n].problem.as_ref().unwrap().message.clone();
        assert_eq!(message(0), "“docs” is a folder, not a file.");
        assert_eq!(message(1), "“x.png” is not a text file.");
    }

    #[cfg(unix)]
    #[test]
    fn a_pipe_does_not_hang() {
        let f = Fixture::new();
        let made = std::process::Command::new("mkfifo")
            .arg(f.root.join("pipe.md"))
            .status()
            .unwrap();
        assert!(made.success());
        f.open(&["pipe.md"]);
        let (documents, _) = f.documents.ready();
        assert_eq!(
            documents[0].problem.as_ref().unwrap().kind,
            ProblemKind::Unreadable
        );
    }

    #[test]
    fn large_files_need_consent() {
        let f = Fixture::new();
        let path = f.root.join("big.md");
        let file = File::create(&path).unwrap();
        file.set_len(LARGE + 1).unwrap();
        assert_eq!(read(&path, false).unwrap_err().kind, ProblemKind::Large);
        // A hole reads as zero bytes; that it is read at all is the point here.
        assert_eq!(read(&path, true).unwrap_err().kind, ProblemKind::Unreadable);
    }

    #[test]
    fn follows_the_disk() {
        let f = Fixture::new();
        let path = f.write("a.md", "one");
        f.open(&["a.md"]);
        let (documents, _) = f.documents.ready();
        let tab = documents[0].tab;

        fs::write(&path, "two").unwrap();
        assert_eq!(f.event(), Event::Updated { tab });
        let updated = f.documents.document(tab).unwrap();
        assert!(updated.revision > documents[0].revision);

        // Same bytes: nothing to tell.
        fs::write(&path, "two").unwrap();
        f.quiet();

        fs::remove_file(&path).unwrap();
        assert_eq!(f.event(), Event::Missing { tab });
        let gone = f.documents.document(tab).unwrap();
        assert!(gone.gone && gone.problem.is_none());
        assert!(f.documents.reload(tab, false).unwrap().gone);

        fs::write(&path, "two").unwrap();
        assert_eq!(f.event(), Event::Updated { tab });
        assert!(!f.documents.document(tab).unwrap().gone);
    }

    #[test]
    fn a_missing_file_opens_when_it_appears() {
        let f = Fixture::new();
        f.open(&["a.md"]);
        let (documents, _) = f.documents.ready();
        let tab = documents[0].tab;
        f.write("a.md", "here");
        assert_eq!(f.event(), Event::Updated { tab });
        assert!(f.documents.document(tab).unwrap().problem.is_none());
    }

    #[test]
    fn permission_for_remote_images_belongs_to_one_document() {
        let f = Fixture::new();
        let a = f.write("a.md", "a");
        let b = f.write("b.md", "b");
        f.open(&["a.md"]);
        let tab = f.documents.ready().0[0].tab;
        assert!(f.documents.allow_remote_images(tab).unwrap().remote_allowed);
        assert!(f.documents.reload(tab, false).unwrap().remote_allowed);
        assert!(!f.documents.show(tab, &b, None).unwrap().remote_allowed);
        assert!(f.documents.show(tab, &a, None).unwrap().remote_allowed);
        f.documents.close(tab);
        assert!(f.documents.document(tab).is_none());
    }

    #[test]
    fn a_fragment_is_delivered_once() {
        let f = Fixture::new();
        f.write("a.md", "a");
        let b = f.write("b.md", "b");
        f.open(&["a.md"]);
        let tab = f.documents.ready().0[0].tab;
        let shown = f.documents.show(tab, &b, Some("md-x".into())).unwrap();
        assert_eq!(shown.fragment.as_deref(), Some("md-x"));
        assert_eq!(f.documents.reload(tab, false).unwrap().fragment, None);
    }

    #[test]
    fn only_known_paths_can_be_named() {
        let f = Fixture::new();
        let a = f.write("a.md", "a");
        let b = f.write("b.md", "b");
        assert_eq!(f.documents.handed_out(&paths::display(&a)), None);
        f.open(&["a.md"]);
        f.documents.ready();
        assert_eq!(f.documents.handed_out(&paths::display(&a)), Some(a));
        assert_eq!(f.documents.handed_out(&paths::display(&b)), None);
        let text = f.documents.hand_out(&b);
        assert_eq!(f.documents.handed_out(&text), Some(b));
    }
}
