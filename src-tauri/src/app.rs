//! Puts the pieces together: plugins, window, and the ways files come in.

use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};

use serde::Serialize;
use tauri::{AppHandle, DragDropEvent, Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_window_state::StateFlags;

use crate::{
    cli,
    documents::{Documents, Event, Request, TabId},
    images, ipc, paths,
    store::Store,
    timing,
    updates::{self, Updates},
    window,
};

/// What commands and handlers share.
pub struct Shared {
    pub documents: Arc<Documents>,
    pub store: Store,
    pub updates: Updates,
    #[cfg(target_os = "linux")]
    pub integration: Option<crate::appimage::Integration>,
    /// Set once the window may be seen.
    pub shown: AtomicBool,
    /// When the launch started whose file is not on screen yet.
    pub forwarded: Mutex<Option<u64>>,
}

pub fn run(documents: Arc<Documents>) -> tauri::Result<()> {
    let opener = documents.clone();
    #[cfg(target_os = "linux")]
    window::prepare();

    let builder = tauri::Builder::default()
        // First, so that a second process ends before it does anything else.
        .plugin(tauri_plugin_single_instance::init({
            let documents = documents.clone();
            move |app, args, cwd| {
                let args = args.into_iter().skip(1).map(Into::into);
                if let cli::Command::Run(launch) = cli::parse(args) {
                    second_launch(app, &documents, &launch, Path::new(&cwd));
                }
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        // Used from Rust only: its commands are not in capabilities/default.json.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            // Its script would open links by itself, past `follow_link`.
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED)
                .build(),
        )
        .register_asynchronous_uri_scheme_protocol(images::SCHEME, {
            let documents = documents.clone();
            move |_, request, responder| {
                let documents = documents.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    responder.respond(images::respond(&documents, &request));
                });
            }
        })
        .invoke_handler(ipc::handler())
        .setup(move |app| Ok(setup(app.handle(), documents)?))
        .on_window_event(|window, event| match event {
            WindowEvent::DragDrop(event) => on_drag(window.app_handle(), event),
            WindowEvent::ThemeChanged(theme) => window::set_background(window.app_handle(), *theme),
            _ => {}
        });

    #[cfg(target_os = "macos")]
    let builder = builder
        .enable_macos_default_menu(false)
        .on_web_content_process_terminate(|webview| window::revive(webview.app_handle()))
        .menu(crate::menu::build)
        .on_menu_event(|app, event| {
            #[derive(Clone, Serialize)]
            struct Menu<'a> {
                command: &'a str,
            }
            let command = event.id().as_ref();
            let _ = app.emit("menu", Menu { command });
        });

    builder
        .build(tauri::generate_context!())?
        .run(move |app, event| on_run_event(app, &opener, event));
    Ok(())
}

fn setup(app: &AppHandle, documents: Arc<Documents>) -> tauri::Result<()> {
    let file = app.path().app_data_dir().map(|dir| dir.join("state.json"));
    documents.listen({
        let app = app.clone();
        move |event| on_document_event(&app, event)
    });
    app.manage(Shared {
        documents,
        store: Store::open(file.ok()),
        updates: Updates::new(),
        #[cfg(target_os = "linux")]
        integration: crate::appimage::Integration::current(),
        shown: AtomicBool::new(false),
        forwarded: Mutex::new(None),
    });
    window::create(app)?;
    timing::mark("window-created");

    #[cfg(target_os = "linux")]
    std::thread::spawn({
        let app = app.clone();
        move || {
            if let Some(integration) = &app.state::<Shared>().integration {
                integration.refresh();
            }
        }
    });
    Ok(())
}

#[cfg_attr(not(target_os = "macos"), allow(unused_variables))]
fn on_run_event(app: &AppHandle, documents: &Arc<Documents>, event: RunEvent) {
    match event {
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => {
            let paths = urls.iter().filter_map(|url| url.to_file_path().ok());
            open(app, documents, paths.collect());
        }
        RunEvent::Exit => {
            if let Some(shared) = app.try_state::<Shared>() {
                shared.store.flush();
            }
            #[cfg(target_os = "linux")]
            window::leave_clipboard();
            if app.try_state::<Shared>().is_some() {
                updates::at_exit(app);
            }
        }
        _ => {}
    }
}

/// The files of a launch, seen from the folder it came from.
pub fn paths_of(launch: &cli::Launch, cwd: &Path) -> Vec<PathBuf> {
    launch
        .files
        .iter()
        .map(|file| paths::from_argument(file, cwd))
        .collect()
}

/// Opens files the user chose. macOS also calls this before `setup`, for the file
/// that started the app, so `Shared` may not exist yet.
pub fn open(app: &AppHandle, documents: &Arc<Documents>, paths: Vec<PathBuf>) {
    if paths.is_empty() {
        return;
    }
    documents.open(Request {
        paths,
        activate: true,
        fragment: None,
    });
    window::to_front(app, None);
}

fn second_launch(app: &AppHandle, documents: &Arc<Documents>, launch: &cli::Launch, cwd: &Path) {
    let started = launch.started.unwrap_or_else(timing::unix_ms);
    let paths = paths_of(launch, cwd);
    // Missing for a moment after the plugin starts to listen.
    if let Some(shared) = app.try_state::<Shared>() {
        if !paths.is_empty() {
            *lock(&shared.forwarded) = Some(started);
        }
    }
    let empty = paths.is_empty();
    documents.open(Request {
        paths,
        activate: true,
        fragment: None,
    });
    window::to_front(app, launch.activation_token.clone());
    if empty {
        timing::mark_since("reopened", started);
    }
}

/// The file of a forwarded launch is on screen.
pub fn forwarded_is_shown(shared: &Shared) {
    if let Some(started) = lock(&shared.forwarded).take() {
        timing::mark_since("reopened", started);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

fn on_drag(app: &AppHandle, event: &DragDropEvent) {
    // Dragged links and pictures arrive here too, as text that is no path.
    let files = |paths: &[PathBuf]| -> Vec<PathBuf> {
        paths.iter().filter(|p| p.is_absolute()).cloned().collect()
    };
    let over = match event {
        DragDropEvent::Enter { paths, .. } if !files(paths).is_empty() => true,
        DragDropEvent::Drop { paths, .. } => {
            open(app, &app.state::<Shared>().documents, files(paths));
            false
        }
        DragDropEvent::Leave => false,
        _ => return,
    };
    #[derive(Clone, Serialize)]
    struct Drag {
        over: bool,
    }
    let _ = app.emit("drag", Drag { over });
}

#[derive(Clone, Serialize)]
struct Opened {
    tab: TabId,
    activate: bool,
}

#[derive(Clone, Serialize)]
struct Tab {
    tab: TabId,
}

fn on_document_event(app: &AppHandle, event: Event) {
    let shared = app.state::<Shared>();
    let _ = match event {
        Event::Opened { tab, activate } => {
            if remember(&shared, &[tab]) {
                ipc::settings_changed(app);
            }
            app.emit("document_opened", Opened { tab, activate })
        }
        Event::Updated { tab } => app.emit("document_updated", Tab { tab }),
        Event::Missing { tab } => app.emit("document_missing", Tab { tab }),
        Event::Activated { tab } => {
            forwarded_is_shown(&shared);
            app.emit("tab_activated", Tab { tab })
        }
    };
}

/// Puts opened files on the list of recent ones, unless they could not be read.
/// Returns whether that changed the list.
pub fn remember(shared: &Shared, tabs: &[TabId]) -> bool {
    shared.store.change(|data| {
        // Backwards, so that the first file ends up first.
        for &tab in tabs.iter().rev() {
            if let Some(path) = shared.documents.readable(tab) {
                data.add_recent(&path);
            }
        }
    })
}

pub fn is_shown(app: &AppHandle) -> bool {
    app.try_state::<Shared>()
        .is_some_and(|shared| shared.shown.load(Ordering::Acquire))
}
