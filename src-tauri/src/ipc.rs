//! The commands of ui/src/api.ts, one function each. docs/ipc.md explains them.
//!
//! Commands marked `async` run on a worker thread, as they may read files. The
//! rest run on the main thread, in the order in which the UI called them.

use serde::Serialize;
use tauri::{command, ipc::Invoke, AppHandle, Emitter, Manager, State, Wry};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::{
    app::{self, Shared},
    documents::{Document, Request, TabId},
    editor,
    links::{self, Follow},
    paths,
    store::{Editor, Position},
    timing,
    updates::{self, Next, Outcome},
    window,
};

/// A rejection, which the contract reserves for bugs in the UI.
type Reply<T> = Result<T, String>;

pub fn handler() -> impl Fn(Invoke<Wry>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        activated,
        choose_editor,
        clear_recent,
        close_tab,
        copy_text,
        dismiss_file_manager_offer,
        document,
        follow_link,
        install_update,
        load_remote_images,
        mark,
        navigate,
        open_dialog,
        open_in_editor,
        open_paths,
        painted,
        print,
        quit,
        ready,
        reload,
        restart,
        save_position,
        set_automatic_updates,
        set_file_manager,
        set_text_size,
    ]
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentFile {
    path: String,
    name: String,
    folder: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileManager {
    registered: bool,
    offer: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSettings {
    automatic: bool,
    next: Option<Next>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    text_size: u32,
    recent: Vec<RecentFile>,
    editor: Option<String>,
    file_manager: Option<FileManager>,
    updates: Option<UpdateSettings>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Startup {
    platform: &'static str,
    version: &'static str,
    settings: Settings,
    documents: Vec<Document>,
    active: Option<TabId>,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LinkResult {
    Fragment { id: String },
    Document { document: Box<Document> },
    Handled,
    Failed { message: String },
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum EditorResult {
    Opened,
    Cancelled,
    Failed { message: String },
}

fn settings(shared: &Shared) -> Settings {
    #[cfg(target_os = "linux")]
    let registered = shared.integration.as_ref().map(|i| i.is_registered());
    #[cfg(not(target_os = "linux"))]
    let registered: Option<bool> = None;
    shared.store.read(|data| Settings {
        text_size: data.text_size(),
        recent: data
            .recent()
            .iter()
            .map(|path| RecentFile {
                path: shared.documents.hand_out(path),
                name: paths::name(path),
                folder: paths::folder(path),
            })
            .collect(),
        editor: data.editor().map(|editor| editor.name.clone()),
        file_manager: registered.map(|registered| FileManager {
            registered,
            offer: !registered && !data.offer_dismissed(),
        }),
        updates: shared.updates.possible().then(|| UpdateSettings {
            automatic: data.updates(),
            next: shared.updates.next(data.found_update()),
        }),
    })
}

pub fn settings_changed(app: &AppHandle) {
    let _ = app.emit("settings_changed", settings(&app.state::<Shared>()));
}

/// Adds the remembered position, which the tabs know nothing about.
fn with_position(shared: &Shared, mut document: Document) -> Document {
    let key = paths::display(&document.key);
    document.position = shared.store.read(|data| data.position(&key));
    document
}

fn reply(shared: &Shared, document: Option<Document>) -> Reply<Document> {
    document
        .map(|document| with_position(shared, document))
        .ok_or_else(|| "there is no such tab".into())
}

// --- Startup ---------------------------------------------------------------

#[command(async)]
fn ready(shared: State<Shared>) -> Startup {
    timing::mark("ui-ready");
    let (documents, active) = shared.documents.ready();
    let tabs: Vec<_> = documents.iter().map(|document| document.tab).collect();
    app::remember(&shared, &tabs);
    Startup {
        platform: std::env::consts::OS,
        version: env!("CARGO_PKG_VERSION"),
        settings: settings(&shared),
        documents: documents
            .into_iter()
            .map(|document| with_position(&shared, document))
            .collect(),
        active,
    }
}

#[command]
fn painted(app: AppHandle) {
    timing::mark("painted");
    window::show(&app);
    updates::start(&app);
}

#[command]
fn mark(step: &str) {
    // One word, so that every line stays readable by a script.
    if !step.is_empty() && step.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        timing::mark(step);
    }
}

// --- Documents -------------------------------------------------------------

#[command(async)]
fn document(shared: State<Shared>, tab: TabId) -> Reply<Document> {
    reply(&shared, shared.documents.document(tab))
}

#[command]
fn open_dialog(app: AppHandle, shared: State<Shared>) {
    let mut dialog = app.dialog().file().set_title("Open");
    if let Some(window) = window::main(&app) {
        dialog = dialog.set_parent(&window);
    }
    let folder = shared.documents.active_path();
    if let Some(folder) = folder.as_deref().and_then(|path| path.parent()) {
        dialog = dialog.set_directory(folder);
    }
    // macOS has no choice of filters and would grey out every other text file.
    if !cfg!(target_os = "macos") {
        let mut extensions = paths::MARKDOWN_EXTENSIONS.to_vec();
        extensions.push("MD");
        dialog = dialog
            .add_filter("Markdown", &extensions)
            .add_filter("All files", &["*"]);
    }
    dialog.pick_files(move |files| {
        let files = files.into_iter().flatten();
        let paths = files.filter_map(|f| f.into_path().ok()).collect();
        app::open(&app, &app.state::<Shared>().documents, paths);
    });
}

#[command]
fn open_paths(app: AppHandle, shared: State<Shared>, paths: Vec<String>) -> Reply<()> {
    let paths = paths
        .iter()
        .map(|path| shared.documents.handed_out(path))
        .collect::<Option<Vec<_>>>()
        .ok_or("a path was not offered before")?;
    app::open(&app, &shared.documents, paths);
    Ok(())
}

#[command(async)]
fn navigate(app: AppHandle, shared: State<Shared>, tab: TabId, path: &str) -> Reply<Document> {
    let path = shared
        .documents
        .handed_out(path)
        .ok_or("the path was not offered before")?;
    let document = reply(&shared, shared.documents.show(tab, &path, None))?;
    update_title(&app, &shared, tab);
    Ok(document)
}

#[command(async)]
fn follow_link(
    app: AppHandle,
    shared: State<Shared>,
    tab: TabId,
    href: &str,
    new_tab: bool,
) -> Reply<LinkResult> {
    let from = shared.documents.path(tab).ok_or("there is no such tab")?;
    let failed = |message: String| Ok(LinkResult::Failed { message });
    match links::decide(&from, href) {
        Follow::Fragment(id) => Ok(LinkResult::Fragment { id }),
        Follow::Nothing => Ok(LinkResult::Handled),
        Follow::Failed(message) => failed(message),
        Follow::Document { path, fragment } if new_tab => {
            shared.documents.open(Request {
                paths: vec![path],
                // As in a browser: several links can be opened without leaving the text.
                activate: false,
                fragment,
            });
            Ok(LinkResult::Handled)
        }
        Follow::Document { path, fragment } => {
            let document = reply(&shared, shared.documents.show(tab, &path, fragment))?;
            update_title(&app, &shared, tab);
            Ok(LinkResult::Document {
                document: Box::new(document),
            })
        }
        Follow::Reveal(path) => match app.opener().reveal_item_in_dir(&path) {
            Ok(()) => Ok(LinkResult::Handled),
            Err(_) => failed(format!(
                "“{}” could not be shown in the file manager.",
                paths::name(&path)
            )),
        },
        Follow::Browser(url) => match browse(&app, &url) {
            Ok(()) => Ok(LinkResult::Handled),
            Err(_) => failed("No application could open this link.".into()),
        },
    }
}

fn browse(app: &AppHandle, url: &str) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    if std::env::var_os("APPDIR").is_some() {
        // The plugin would start the browser with the AppImage's libraries.
        let mut command = std::process::Command::new("xdg-open");
        command.arg(url);
        return crate::children::spawn(command).map_err(|error| error.to_string());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|error| error.to_string())
}

#[command(async)]
fn reload(app: AppHandle, shared: State<Shared>, tab: TabId, force: bool) -> Reply<Document> {
    let document = reply(&shared, shared.documents.reload(tab, force))?;
    if force && app::remember(&shared, &[tab]) {
        settings_changed(&app);
    }
    Ok(document)
}

#[command]
fn close_tab(shared: State<Shared>, tab: TabId) {
    shared.documents.close(tab);
}

#[command(async)]
fn load_remote_images(shared: State<Shared>, tab: TabId) -> Reply<Document> {
    reply(&shared, shared.documents.allow_remote_images(tab))
}

#[command]
fn activated(app: AppHandle, shared: State<Shared>, tab: Option<TabId>) {
    shared.documents.set_active(tab);
    set_title(&app, &shared);
    app::forwarded_is_shown(&shared);
}

/// After a tab moved on to another document.
fn update_title(app: &AppHandle, shared: &Shared, tab: TabId) {
    if shared.documents.is_active(tab) {
        set_title(app, shared);
    }
}

fn set_title(app: &AppHandle, shared: &Shared) {
    let path = shared.documents.active_path();
    let title = path.map_or("MarkDuck".into(), |path| paths::name(&path));
    if let Some(window) = window::main(app) {
        let _ = window.set_title(&title);
    }
}

#[command]
fn save_position(shared: State<Shared>, tab: TabId, position: Position) {
    if let Some(key) = shared.documents.key(tab) {
        shared
            .store
            .change(|data| data.set_position(&paths::display(&key), position));
    }
}

// --- Editor ----------------------------------------------------------------

#[command(async)]
fn open_in_editor(app: AppHandle, shared: State<Shared>, tab: TabId) -> Reply<EditorResult> {
    let file = shared.documents.path(tab).ok_or("there is no such tab")?;
    let editor = match shared.store.read(|data| data.editor().cloned()) {
        Some(editor) => editor,
        None => match pick_editor(&app) {
            Ok(Some(editor)) => editor,
            Ok(None) => return Ok(EditorResult::Cancelled),
            Err(message) => return Ok(EditorResult::Failed { message }),
        },
    };
    Ok(match editor::open(&editor, &file) {
        Ok(()) => EditorResult::Opened,
        Err(message) => EditorResult::Failed { message },
    })
}

#[command(async)]
fn choose_editor(app: AppHandle) -> EditorResult {
    match pick_editor(&app) {
        Ok(Some(_)) => EditorResult::Opened,
        Ok(None) => EditorResult::Cancelled,
        Err(message) => EditorResult::Failed { message },
    }
}

/// Waits for the dialog, and remembers the choice.
fn pick_editor(app: &AppHandle) -> Result<Option<Editor>, String> {
    let (folder, extension) = editor::applications();
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Choose an application for editing")
        .add_filter("Applications", &[extension]);
    if cfg!(target_os = "linux") {
        dialog = dialog.add_filter("All files", &["*"]);
    }
    if let Some(folder) = folder {
        dialog = dialog.set_directory(folder);
    }
    if let Some(window) = window::main(app) {
        dialog = dialog.set_parent(&window);
    }
    let Some(path) = dialog.blocking_pick_file() else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|error| error.to_string())?;
    let editor = editor::from_choice(&path)?;
    app.state::<Shared>()
        .store
        .change(|data| data.set_editor(editor.clone()));
    settings_changed(app);
    Ok(Some(editor))
}

// --- Everything else -------------------------------------------------------

#[command]
async fn print(app: AppHandle) -> Reply<()> {
    // GTK's print dialog runs its own event loop. Opened while WebKit is still
    // busy with the key press that asked for it, the page misses the next key
    // press after the dialog is closed.
    #[cfg(target_os = "linux")]
    std::thread::sleep(std::time::Duration::from_millis(30));
    let window = window::main(&app).ok_or("there is no window")?;
    window.print().map_err(|error| error.to_string())
}

#[command]
fn set_text_size(shared: State<Shared>, percent: u32) {
    shared.store.change(|data| data.set_text_size(percent));
}

#[command]
fn clear_recent(app: AppHandle, shared: State<Shared>) {
    shared.store.change(|data| data.clear_recent());
    settings_changed(&app);
}

#[command(async)]
fn set_file_manager(app: AppHandle, registered: bool) -> Reply<()> {
    #[cfg(target_os = "linux")]
    if let Some(integration) = &app.state::<Shared>().integration {
        let result = if registered {
            integration.register()
        } else {
            integration.unregister()
        };
        settings_changed(&app);
        return result.map_err(|error| error.to_string());
    }
    let _ = (app, registered);
    Err("this is not an AppImage".into())
}

#[command]
fn dismiss_file_manager_offer(app: AppHandle, shared: State<Shared>) {
    shared.store.change(|data| data.dismiss_offer());
    settings_changed(&app);
}

#[command]
fn set_automatic_updates(app: AppHandle, on: bool) {
    updates::set_automatic(&app, on);
}

#[command]
async fn install_update(app: AppHandle) -> Reply<Outcome> {
    // It waits for the network and for a password.
    tauri::async_runtime::spawn_blocking(move || updates::install_found(&app))
        .await
        .map_err(|error| error.to_string())
}

#[command]
fn restart(app: AppHandle) {
    updates::restart(&app);
}

#[command]
fn copy_text(text: String) -> Reply<()> {
    #[cfg(target_os = "linux")]
    {
        // On the main thread already, where GTK has to be used.
        gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).set_text(&text);
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    arboard::Clipboard::new()
        .and_then(|mut clipboard| clipboard.set_text(text))
        .map_err(|error| error.to_string())
}

#[command]
fn quit(app: AppHandle) {
    // Closing rather than exiting lets the window's size be saved.
    if let Some(window) = window::main(&app) {
        let _ = window.close();
    }
}
