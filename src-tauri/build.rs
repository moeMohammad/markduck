/// What the UI may call. Everything here also needs a line in
/// capabilities/default.json; anything else is refused at run time.
const COMMANDS: &[&str] = &[
    "activated",
    "choose_editor",
    "clear_recent",
    "close_tab",
    "copy_text",
    "dismiss_file_manager_offer",
    "document",
    "follow_link",
    "install_update",
    "load_remote_images",
    "mark",
    "navigate",
    "open_dialog",
    "open_in_editor",
    "open_paths",
    "painted",
    "print",
    "quit",
    "ready",
    "reload",
    "restart",
    "save_position",
    "set_automatic_updates",
    "set_file_manager",
    "set_text_size",
];

fn main() {
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("tauri-build failed");
}
