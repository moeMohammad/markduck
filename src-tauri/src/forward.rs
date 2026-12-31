//! Hands the files of a second launch to the running MarkDuck.
//!
//! The single-instance plugin does the same, but only once GTK is up, and it
//! cannot pass two things on: the launcher's activation token, without which
//! Wayland refuses to raise the running window, and the caller's folder, which
//! an AppImage changes before we start. The plugin still answers at the other
//! end, and still catches two launches at the same moment.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    time::Duration,
};

use tauri::Url;
use zbus::blocking::connection::Builder;

use crate::{
    cli::{STARTED_OPTION, TOKEN_OPTION},
    paths, timing,
};

// Both are fixed by the plugin, from the identifier in tauri.conf.json.
const NAME: &str = "io.github.moemohammad.markduck.SingleInstance";
const OBJECT: &str = "/io/github/moemohammad/markduck/SingleInstance";

/// Returns whether another process took the files, so that this one can end.
pub fn to_running_instance(files: &[OsString], cwd: &Path) -> bool {
    send(files, cwd).is_ok()
}

fn send(files: &[OsString], cwd: &Path) -> zbus::Result<()> {
    let mut args = vec!["markduck".to_owned()];
    if let Some(token) = activation_token() {
        args.push(format!("{TOKEN_OPTION}{token}"));
    }
    args.push(format!("{STARTED_OPTION}{}", timing::started_unix_ms()));
    args.push("--".into());
    args.extend(files.iter().map(|file| argument(file, cwd)));

    // Fails at once when nobody has the name, which is the usual case.
    Builder::session()?
        .method_timeout(Duration::from_secs(5))
        .build()?
        .call_method(
            Some(NAME),
            OBJECT,
            Some("org.SingleInstance.DBus"),
            "ExecuteCallback",
            &(args, paths::display(cwd)),
        )?;
    Ok(())
}

/// D-Bus carries only Unicode; a file URL can express any other name.
fn argument(file: &OsString, cwd: &Path) -> String {
    let path = paths::from_argument(file, cwd);
    match path.to_str() {
        Some(path) => path.to_owned(),
        None => Url::from_file_path(&path).map_or_else(|()| paths::display(&path), Into::into),
    }
}

fn activation_token() -> Option<String> {
    ["XDG_ACTIVATION_TOKEN", "DESKTOP_STARTUP_ID"]
        .iter()
        .find_map(|name| std::env::var(name).ok())
        .filter(|token| !token.is_empty())
}

/// The folder that relative names on the command line belong to.
pub fn caller_folder() -> PathBuf {
    // An AppImage changes the folder on its way to us. Mounted, it leaves the
    // original in OWD; unpacked, for lack of FUSE, only the shell's PWD has it.
    let appimage = std::env::var_os("APPIMAGE").is_some();
    ["OWD", "PWD"]
        .into_iter()
        .filter(|_| appimage)
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .find(|path| path.is_absolute())
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::os::unix::ffi::OsStringExt;

    use super::*;

    #[test]
    fn any_file_name_survives() {
        let cwd = Path::new("/docs");
        assert_eq!(argument(&"a.md".into(), cwd), "/docs/a.md");
        let odd = OsString::from_vec(b"\xFF.md".to_vec());
        let sent = argument(&odd, cwd);
        assert_eq!(
            paths::from_argument(sent.as_ref(), Path::new("/")),
            cwd.join(&odd)
        );
    }
}
