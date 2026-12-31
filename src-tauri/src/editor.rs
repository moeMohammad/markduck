//! "Open in editor": picking an application and starting it.

use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
    process::Command,
};

use crate::{children, paths, store::Editor};

/// Where the file dialog starts, and what it offers first.
pub fn applications() -> (Option<PathBuf>, &'static str) {
    if cfg!(target_os = "macos") {
        (Some("/Applications".into()), "app")
    } else if cfg!(windows) {
        (std::env::var_os("ProgramFiles").map(Into::into), "exe")
    } else {
        (Some("/usr/share/applications".into()), "desktop")
    }
}

/// Turns what the user picked into an editor, or explains why it cannot be one.
pub fn from_choice(path: &Path) -> Result<Editor, String> {
    if is_markduck(path) {
        return Err("MarkDuck only reads files. Choose another application.".into());
    }
    let refused = || {
        format!(
            "“{}” is not an application that can be started.",
            paths::name(path)
        )
    };
    let name = if is_desktop_entry(path) {
        let entry = read_entry(path).ok_or_else(refused)?;
        let command = entry.command(Path::new("")).ok_or_else(refused)?;
        if find_program(&command[0]).is_some_and(|program| is_markduck(&program)) {
            return Err("MarkDuck only reads files. Choose another application.".into());
        }
        entry.name
    } else if is_startable(path) {
        path.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    } else {
        return Err(refused());
    };
    Ok(Editor {
        name,
        path: path.to_path_buf(),
    })
}

pub fn open(editor: &Editor, file: &Path) -> Result<(), String> {
    let failed = |reason: &str| format!("{} could not be started: {reason}.", editor.name);
    if !editor.path.exists() {
        return Err(failed("it is no longer installed"));
    }
    let command = if is_desktop_entry(&editor.path) {
        entry_command(&editor.path, file).map_err(|reason| failed(&reason))?
    } else if cfg!(target_os = "macos") && paths::extension(&editor.path) == "app" {
        let mut command = Command::new("/usr/bin/open");
        command.arg("-a").arg(&editor.path).arg("--").arg(file);
        command
    } else {
        let mut command = Command::new(&editor.path);
        command.arg(file);
        command
    };
    children::spawn(command).map_err(|error| failed(&error.to_string()))
}

fn is_desktop_entry(path: &Path) -> bool {
    cfg!(target_os = "linux") && paths::extension(path) == "desktop"
}

fn read_entry(path: &Path) -> Option<crate::desktop_entry::Entry> {
    crate::desktop_entry::Entry::parse(&std::fs::read_to_string(path).ok()?)
}

fn entry_command(entry: &Path, file: &Path) -> Result<Command, String> {
    let entry = read_entry(entry).ok_or("its desktop entry cannot be read")?;
    let words = entry
        .command(file)
        .ok_or("its desktop entry has no command")?;
    let mut words = words.into_iter();
    let program = words.next().unwrap_or_default();
    let mut command = if entry.terminal {
        let (terminal, arguments) = terminal().ok_or("no terminal was found")?;
        let mut command = Command::new(terminal);
        command.args(arguments).arg(program);
        command
    } else {
        Command::new(program)
    };
    command.args(words);
    Ok(command)
}

/// A terminal, and what it needs before the command to run.
fn terminal() -> Option<(PathBuf, &'static [&'static str])> {
    let known: [(&str, &[&str]); 11] = [
        ("xdg-terminal-exec", &[]),
        ("konsole", &["-e"]),
        ("ptyxis", &["--"]),
        ("gnome-terminal", &["--"]),
        ("kgx", &["--"]),
        ("xfce4-terminal", &["-x"]),
        ("alacritty", &["-e"]),
        ("kitty", &[]),
        ("foot", &[]),
        ("wezterm", &["start", "--"]),
        ("xterm", &["-e"]),
    ];
    known
        .iter()
        .find_map(|(name, arguments)| Some((find_program(OsStr::new(name))?, *arguments)))
}

pub fn find_program(name: &OsStr) -> Option<PathBuf> {
    let path = Path::new(name);
    if path.is_absolute() {
        return is_startable(path).then(|| path.to_path_buf());
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|folder| folder.join(path))
        .find(|candidate| is_startable(candidate))
}

fn is_startable(path: &Path) -> bool {
    if cfg!(target_os = "macos") && paths::extension(path) == "app" {
        return path.is_dir();
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        path.is_file() && paths::extension(path) == "exe"
    }
}

/// Opening a file in MarkDuck from MarkDuck would lead nowhere.
fn is_markduck(path: &Path) -> bool {
    let key = paths::key(path);
    let same = |other: PathBuf| {
        let other = paths::key(&other);
        // On macOS the program lies inside the .app that is picked.
        other == key || (paths::extension(&key) == "app" && other.starts_with(&key))
    };
    std::env::current_exe().is_ok_and(same)
        || std::env::var_os("APPIMAGE").is_some_and(|image| same(image.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markduck_is_no_editor() {
        let me = std::env::current_exe().unwrap();
        assert!(from_choice(&me).unwrap_err().contains("only reads"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn accepts_desktop_entries_and_programs() {
        let dir = tempfile::tempdir().unwrap();
        let entry = |name: &str, exec: &str| {
            let path = dir.path().join(name);
            let text = format!("[Desktop Entry]\nName=My Editor\nExec={exec}\n");
            std::fs::write(&path, text).unwrap();
            path
        };
        let good = entry("good.desktop", "sh -c true %f");
        assert_eq!(from_choice(&good).unwrap().name, "My Editor");
        let me = std::env::current_exe().unwrap();
        let itself = entry("me.desktop", &format!("\"{}\" %F", me.display()));
        assert!(from_choice(&itself).unwrap_err().contains("only reads"));
        assert_eq!(from_choice(Path::new("/bin/sh")).unwrap().name, "sh");
        assert!(from_choice(Path::new("/etc/passwd")).is_err());
        assert!(from_choice(&dir.path().join("none.desktop")).is_err());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn starts_the_editor_with_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out");
        let desktop = dir.path().join("e.desktop");
        std::fs::write(
            &desktop,
            format!("[Desktop Entry]\nName=E\nExec=cp %f {}\n", out.display()),
        )
        .unwrap();
        let file = dir.path().join("a b.md");
        std::fs::write(&file, "text").unwrap();
        open(&from_choice(&desktop).unwrap(), &file).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert_eq!(std::fs::read_to_string(out).unwrap(), "text");

        let gone = Editor {
            name: "Old".into(),
            path: dir.path().join("old"),
        };
        assert_eq!(
            open(&gone, &file).unwrap_err(),
            "Old could not be started: it is no longer installed."
        );
    }
}
