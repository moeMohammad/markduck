//! The macOS menu bar. Its items send the same commands as the ⋯ menu.

use tauri::{
    menu::{
        Menu, MenuBuilder, MenuItemBuilder, SubmenuBuilder, HELP_SUBMENU_ID, WINDOW_SUBMENU_ID,
    },
    AppHandle, Wry,
};

pub fn build(app: &AppHandle<Wry>) -> tauri::Result<Menu<Wry>> {
    // The id is the MenuCommand that the UI receives.
    let item = |id: &str, text: &str, keys: &str| {
        let item = MenuItemBuilder::with_id(id, text);
        if keys.is_empty() {
            item.build(app)
        } else {
            item.accelerator(keys).build(app)
        }
    };

    let markduck = SubmenuBuilder::new(app, "MarkDuck")
        .item(&item("about", "About MarkDuck", "")?)
        .separator()
        .services()
        .separator()
        .hide()
        .hide_others()
        .show_all()
        .separator()
        .quit()
        .build()?;
    let file = SubmenuBuilder::new(app, "File")
        .item(&item("open", "Open…", "Cmd+O")?)
        .item(&item("clear_recent", "Clear Recent Files", "")?)
        .separator()
        .item(&item("close_tab", "Close Tab", "Cmd+W")?)
        .item(&item("reload", "Reload", "Cmd+R")?)
        .separator()
        .item(&item("open_in_editor", "Open in Editor", "Cmd+E")?)
        .item(&item("change_editor", "Change Editor…", "")?)
        .separator()
        .item(&item("print", "Print…", "Cmd+P")?)
        .build()?;
    let edit = SubmenuBuilder::new(app, "Edit")
        .undo()
        .redo()
        .separator()
        .cut()
        .copy()
        .paste()
        .select_all()
        .separator()
        .item(&item("find", "Find…", "Cmd+F")?)
        .build()?;
    let view = SubmenuBuilder::new(app, "View")
        .item(&item("outline", "Outline", "Cmd+Shift+O")?)
        .separator()
        .item(&item("text_larger", "Larger Text", "Cmd+=")?)
        .item(&item("text_smaller", "Smaller Text", "Cmd+-")?)
        .item(&item("text_reset", "Normal Text Size", "Cmd+0")?)
        .separator()
        .fullscreen()
        .build()?;
    let go = SubmenuBuilder::new(app, "Go")
        .item(&item("back", "Back", "Cmd+[")?)
        .item(&item("forward", "Forward", "Cmd+]")?)
        .build()?;
    let window = SubmenuBuilder::with_id(app, WINDOW_SUBMENU_ID, "Window")
        .minimize()
        .maximize()
        .separator()
        .item(&item("next_tab", "Next Tab", "Ctrl+Tab")?)
        .item(&item("previous_tab", "Previous Tab", "Ctrl+Shift+Tab")?)
        .build()?;
    let help = SubmenuBuilder::with_id(app, HELP_SUBMENU_ID, "Help").build()?;

    MenuBuilder::new(app)
        .items(&[&markduck, &file, &edit, &view, &go, &window, &help])
        .build()
}
