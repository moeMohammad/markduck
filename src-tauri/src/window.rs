//! The one window: creating, showing and raising it.

use std::{sync::atomic::Ordering, time::Duration};

use tauri::{
    webview::{Color, NewWindowResponse},
    AppHandle, Manager, Theme, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

use crate::{app, timing};

const LABEL: &str = "main";
/// The window appears after this long even if the UI has not said it is ready.
const SHOW_ANYWAY: Duration = Duration::from_secs(1);

pub fn main(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(LABEL)
}

/// Must run before GTK starts.
#[cfg(target_os = "linux")]
pub fn prepare() {
    // Wayland's name for our windows, by which desktops find icon and entry.
    gtk::glib::set_prgname(Some("markduck"));

    // The AppImage's start script pins the variant of that moment, which would keep
    // the page dark after the system turned light.
    let pinned = |theme: String| theme.starts_with("Adwaita:");
    if std::env::var_os("APPDIR").is_some() && std::env::var("GTK_THEME").is_ok_and(pinned) {
        std::env::set_var("GTK_THEME", "Adwaita");
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::default());
    // WebKitGTK creates its folders in any case; they are no data of ours.
    #[cfg(target_os = "linux")]
    let builder = match app.path().app_cache_dir() {
        Ok(folder) => builder.data_directory(folder),
        Err(_) => builder,
    };
    let window = builder
        .title("MarkDuck")
        .inner_size(960.0, 1000.0)
        .min_inner_size(360.0, 300.0)
        .prevent_overflow()
        .visible(false)
        // Leaves no traces of what was read in a browser cache. WebDriver only
        // reaches the regular kind of session.
        .incognito(std::env::var_os("TAURI_WEBVIEW_AUTOMATION").is_none())
        // The UI has its own; the webview's would reload the page or zoom it.
        .browser_accelerator_keys(false)
        .on_navigation(is_app_page)
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .build()?;
    if let Ok(theme) = window.theme() {
        set_background(app, theme);
    }
    #[cfg(target_os = "linux")]
    window.with_webview({
        use webkit2gtk::WebViewExt;
        let app = app.clone();
        move |webview| {
            let webview = webview.inner();
            webview.connect_web_process_terminated(move |_, _| revive(&app));
        }
    })?;

    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(SHOW_ANYWAY);
        show(&app);
    });
    Ok(())
}

/// A document can be too much for the page, which then dies and leaves a dead
/// picture. Loads it again without that document.
#[cfg_attr(windows, allow(dead_code))] // WebView2 shows a page of its own.
pub fn revive(app: &AppHandle) {
    eprintln!("markduck: the page stopped working and is loaded again");
    let documents = &app.state::<app::Shared>().documents;
    if documents.blame_active() {
        if let Some(window) = main(app) {
            let _ = window.reload();
        }
    }
}

/// Links go through `follow_link`; nothing may replace the page itself.
fn is_app_page(url: &Url) -> bool {
    let ours = match (url.scheme(), url.host_str()) {
        ("tauri", Some("localhost")) => !cfg!(windows),
        ("http" | "https", Some("tauri.localhost")) => cfg!(windows),
        ("http", Some("localhost")) => cfg!(dev) && url.port() == Some(1420),
        _ => false,
    };
    ours && matches!(url.path(), "" | "/" | "/index.html")
}

/// What is visible before the page has painted, and while resizing.
pub fn set_background(app: &AppHandle, theme: Theme) {
    let color = match theme {
        Theme::Dark => Color(0x16, 0x16, 0x15, 0xFF),
        _ => Color(0xFD, 0xFD, 0xFC, 0xFF),
    };
    if let Some(window) = main(app) {
        let _ = window.set_background_color(Some(color));
    }
}

/// Only the first call does something.
pub fn show(app: &AppHandle) {
    let shared = app.state::<app::Shared>();
    if shared.shown.swap(true, Ordering::AcqRel) {
        return;
    }
    let Some(window) = main(app) else { return };
    let _ = app.run_on_main_thread(move || {
        let _ = window.show();
        let _ = window.set_focus();
        timing::mark("shown");
    });
}

/// `token` comes from whoever launched the second process and proves to the
/// desktop that the user asked for this.
pub fn to_front(app: &AppHandle, token: Option<String>) {
    // Before that, `show` will bring it up anyway.
    if !app::is_shown(app) {
        return;
    }
    let Some(window) = main(app) else { return };
    let _ = app.run_on_main_thread(move || {
        #[cfg(target_os = "linux")]
        if let (Some(token), Ok(window)) = (token, window.gtk_window()) {
            activation::hand_over(&window, &token);
        }
        #[cfg(not(target_os = "linux"))]
        drop(token);
        let _ = window.unminimize();
        let _ = window.set_focus();
    });
}

#[cfg(target_os = "linux")]
mod activation {
    use std::ffi::{c_char, CString};

    use gtk::{
        gdk::{self, prelude::DisplayExtManual},
        glib::translate::ToGlibPtr,
        prelude::{GtkWindowExt, WidgetExt},
    };

    extern "C" {
        /// In GTK since 3.24.22, but not in its Rust bindings for this crate.
        fn gdk_wayland_display_set_startup_notification_id(
            display: *mut gdk::ffi::GdkDisplay,
            startup_id: *const c_char,
        );
    }

    /// GTK uses the token up with the next request for focus.
    pub fn hand_over(window: &gtk::ApplicationWindow, token: &str) {
        let display = window.display();
        if !display.backend().is_wayland() {
            window.set_startup_id(token);
        } else if let Ok(token) = CString::new(token) {
            // SAFETY: the display is a Wayland one and outlives the call; GTK copies the text.
            unsafe {
                gdk_wayland_display_set_startup_notification_id(
                    display.to_glib_none().0,
                    token.as_ptr(),
                );
            }
        }
    }
}

/// Asks the clipboard manager to keep what was copied after we are gone.
#[cfg(target_os = "linux")]
pub fn leave_clipboard() {
    gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).store();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_app_page_may_load() {
        let allowed = |url: &str| is_app_page(&url.parse().unwrap());
        let base = if cfg!(windows) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        };
        assert!(allowed(base));
        assert!(allowed(&format!("{base}/")));
        assert!(allowed(&format!("{base}/index.html#x")));
        for bad in [
            "https://example.com/",
            "about:blank",
            "file:///etc/passwd",
            "mdimg://localhost/1/x.svg",
            "javascript:alert(1)",
            "data:text/html,x",
            &format!("{base}/assets/other.svg"),
        ] {
            assert!(!allowed(bad), "{bad}");
        }
    }
}
