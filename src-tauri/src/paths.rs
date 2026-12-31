//! Turning whatever names a file into a path, without touching places we must not.

use std::{
    ffi::OsStr,
    path::{Component, Path, PathBuf},
};

use tauri::Url;

/// A file named on a command line, by a drop, or by macOS. Relative names
/// belong to `cwd`, the folder of whoever named it.
pub fn from_argument(argument: &OsStr, cwd: &Path) -> PathBuf {
    if let Some(path) = argument
        .to_str()
        .filter(|text| text.starts_with("file://"))
        .and_then(|text| Url::parse(text).ok())
        .and_then(|url| url.to_file_path().ok())
    {
        return path;
    }
    absolute(Path::new(argument), cwd)
}

/// Absolute, without `.` and `..`, but keeping symlinks as the user wrote them.
fn absolute(path: &Path, cwd: &Path) -> PathBuf {
    let joined = cwd.join(path);
    let path = std::path::absolute(&joined).unwrap_or(joined);
    if !path.components().any(|c| c == Component::ParentDir) {
        return path;
    }
    // `link/..` is the parent of the link's target, so only the file system can tell.
    if let (Some(folder), Some(name)) = (path.parent(), path.file_name()) {
        if let Ok(folder) = dunce::canonicalize(folder) {
            return folder.join(name);
        }
    }
    clean(&path)
}

/// Resolves `..` by text alone.
fn clean(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

/// Two paths with the same key are the same document. Works for files that do
/// not exist yet, which then match by name.
pub fn key(path: &Path) -> PathBuf {
    if let Ok(real) = dunce::canonicalize(path) {
        return real;
    }
    match (path.parent(), path.file_name()) {
        (Some(folder), Some(name)) => dunce::canonicalize(folder)
            .map(|folder| folder.join(name))
            .unwrap_or_else(|_| path.to_path_buf()),
        _ => path.to_path_buf(),
    }
}

pub fn display(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

pub fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

pub fn folder(path: &Path) -> String {
    path.parent().map(display).unwrap_or_default()
}

pub fn extension(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

pub const MARKDOWN_EXTENSIONS: [&str; 4] = ["md", "markdown", "mdown", "mkd"];

pub fn is_markdown(path: &Path) -> bool {
    MARKDOWN_EXTENSIONS.contains(&extension(path).as_str())
}

#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    /// Another machine. On Windows a mere existence check sends it the user's credentials.
    Network,
    /// A device or another name that is not an ordinary file.
    Device,
}

/// The file that a document refers to as `target`. Purely textual: nothing on
/// disk is touched, so that a refused path is never contacted.
pub fn resolve(document: &Path, target: &str) -> Result<PathBuf, Refused> {
    let folder = document.parent().unwrap_or(document);
    let path = clean(&folder.join(target));
    check(
        &document.to_string_lossy(),
        &path.to_string_lossy(),
        cfg!(windows),
    )?;
    // Before `join`, `\\server` in a relative position is an ordinary name on
    // Unix and must be refused by its spelling.
    if share(target).is_some() && share(target) != share(&document.to_string_lossy()) {
        return Err(Refused::Network);
    }
    Ok(path)
}

/// Text-based so that the Windows rules are tested on every system.
fn check(document: &str, path: &str, windows: bool) -> Result<(), Refused> {
    if !windows {
        return Ok(());
    }
    let slashes = path.replace('/', "\\");
    if slashes.starts_with("\\\\.\\") || slashes.starts_with("\\\\?\\") {
        return Err(Refused::Device);
    }
    if let Some(theirs) = share(path) {
        // The user opened a document on that share, so the machine is already trusted.
        if share(document) != Some(theirs) {
            return Err(Refused::Network);
        }
    }
    let rest = match slashes.as_bytes() {
        [drive, b':', ..] if drive.is_ascii_alphabetic() => &slashes[2..],
        _ => &slashes,
    };
    if rest.contains(':') || rest.split('\\').any(is_device_name) {
        return Err(Refused::Device);
    }
    Ok(())
}

const MAX_LINKS: usize = 32;

/// Whether reaching this path would contact another machine, because a symlink
/// on the way leads there or because the system mounts such folders on demand.
/// Looks at one step at a time and stops before the first one that would.
pub fn leads_away(document: &Path, path: &Path) -> bool {
    let trusted = place(document);
    let steps = |path: &Path| -> Vec<PathBuf> {
        let steps = path.components().rev();
        steps.map(|step| step.as_os_str().into()).collect()
    };
    let mut rest = steps(path);
    let mut at = PathBuf::new();
    let mut links = 0;
    while let Some(next) = rest.pop() {
        if next == Path::new("..") {
            at.pop();
            continue;
        }
        let step = at.join(next);
        if place(&step).is_some_and(|place| trusted.as_ref() != Some(&place)) {
            return true;
        }
        match std::fs::read_link(&step) {
            Ok(target) => {
                links += 1;
                if links > MAX_LINKS {
                    return true;
                }
                rest.extend(steps(&target));
            }
            Err(_) => at = step,
        }
    }
    false
}

/// The machine or automatic mount that a path belongs to, if any.
fn place(path: &Path) -> Option<String> {
    if cfg!(windows) {
        let path = path.to_string_lossy();
        // Links are stored in this form even when they stay on a drive.
        let local = path
            .strip_prefix(r"\\?\")
            .filter(|rest| rest.as_bytes().get(1) == Some(&b':'));
        return if local.is_some() { None } else { share(&path) };
    }
    let mut parts = path.components().skip(1);
    let first = parts.next()?.as_os_str().to_str()?;
    // The root of an automounter: naming a host below it connects to the host.
    let host = parts.next()?.as_os_str().to_string_lossy();
    matches!(first, "net" | "afs").then(|| format!("{first}/{host}"))
}

/// `\\server\share`, lower-cased, if the path starts with one.
fn share(path: &str) -> Option<String> {
    let path = path.replace('/', "\\");
    let mut parts = path.strip_prefix("\\\\")?.split('\\');
    let server = parts.next().unwrap_or_default();
    let share = parts.next().unwrap_or_default();
    Some(format!("{server}\\{share}").to_lowercase())
}

/// Names that Windows maps to devices in every folder, whatever the extension.
fn is_device_name(component: &str) -> bool {
    let stem = component
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) {
        return true;
    }
    let mut chars = stem.chars();
    let prefix: String = chars.by_ref().take(3).collect();
    let rest: String = chars.collect();
    matches!(prefix.as_str(), "COM" | "LPT")
        && matches!(
            rest.as_str(),
            "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn links_to_automatic_mounts_are_noticed() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(dir.path()).unwrap();
        let document = root.join("a.md");
        std::fs::create_dir(root.join("img")).unwrap();
        std::fs::write(root.join("img/x.png"), "").unwrap();
        symlink("img", root.join("ok")).unwrap();
        symlink("../img/x.png", root.join("img/up.png")).unwrap();
        symlink("/net/evil.test/share", root.join("far")).unwrap();
        symlink("far/x.png", root.join("indirect.png")).unwrap();
        symlink("loop.png", root.join("loop.png")).unwrap();
        for fine in ["img/x.png", "ok/x.png", "img/up.png", "none/none.png"] {
            assert!(!leads_away(&document, &root.join(fine)), "{fine}");
        }
        for bad in ["far/x.png", "indirect.png", "loop.png"] {
            assert!(leads_away(&document, &root.join(bad)), "{bad}");
        }
        assert!(leads_away(&document, Path::new("/net/evil.test/x.png")));
        assert!(!leads_away(
            Path::new("/net/ours/a.md"),
            Path::new("/net/ours/x.png")
        ));
    }

    #[cfg(windows)]
    #[test]
    fn shares_are_places() {
        assert!(leads_away(
            Path::new(r"C:\docs\a.md"),
            Path::new(r"\\server\share\x.png")
        ));
        assert_eq!(place(Path::new(r"\\?\C:\docs\x.png")), None);
        assert!(place(Path::new(r"\\?\UNC\server\share")).is_some());
        assert!(!leads_away(
            Path::new(r"C:\docs\a.md"),
            Path::new(r"C:\docs\x.png")
        ));
    }

    #[cfg(unix)]
    #[test]
    fn arguments_belong_to_the_callers_folder() {
        let cwd = Path::new("/somewhere/else");
        let path = |arg: &str| from_argument(OsStr::new(arg), cwd);
        assert_eq!(path("a.md"), Path::new("/somewhere/else/a.md"));
        assert_eq!(path("./x/a.md"), Path::new("/somewhere/else/x/a.md"));
        assert_eq!(path("../a.md"), Path::new("/somewhere/a.md"));
        assert_eq!(path("/b.md"), Path::new("/b.md"));
        assert_eq!(path("file:///tmp/a%20b.md"), Path::new("/tmp/a b.md"));
    }

    #[cfg(unix)]
    #[test]
    fn dot_dot_follows_links() {
        let dir = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(dir.path()).unwrap();
        std::fs::create_dir_all(root.join("real/deep")).unwrap();
        std::fs::write(root.join("real/a.md"), "").unwrap();
        std::os::unix::fs::symlink(root.join("real/deep"), root.join("link")).unwrap();
        assert_eq!(
            from_argument(OsStr::new("link/../a.md"), &root),
            root.join("real/a.md")
        );
    }

    #[cfg(unix)]
    #[test]
    fn links_share_a_key_with_their_target() {
        let dir = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(dir.path()).unwrap();
        std::fs::write(root.join("a.md"), "").unwrap();
        std::os::unix::fs::symlink(root.join("a.md"), root.join("b.md")).unwrap();
        assert_eq!(key(&root.join("b.md")), key(&root.join("a.md")));
        assert_eq!(key(&root.join("missing.md")), root.join("missing.md"));
    }

    #[cfg(unix)]
    #[test]
    fn resolves_against_the_document() {
        let doc = Path::new("/docs/guide/a.md");
        assert_eq!(resolve(doc, "b.md").unwrap(), Path::new("/docs/guide/b.md"));
        assert_eq!(resolve(doc, "../c.md").unwrap(), Path::new("/docs/c.md"));
        assert_eq!(resolve(doc, "/x.md").unwrap(), Path::new("/x.md"));
        assert_eq!(
            resolve(doc, "aux.md").unwrap(),
            Path::new("/docs/guide/aux.md")
        );
        assert_eq!(resolve(doc, "//server/x.md"), Err(Refused::Network));
        assert_eq!(resolve(doc, "\\\\server\\x\\y.md"), Err(Refused::Network));
    }

    #[test]
    fn windows_network_paths() {
        let doc = r"C:\docs\a.md";
        assert_eq!(check(doc, r"C:\docs\b.md", true), Ok(()));
        assert_eq!(check(doc, r"\\evil\x\b.md", true), Err(Refused::Network));
        assert_eq!(check(doc, "//evil/x/b.md", true), Err(Refused::Network));
        let shared = r"\\NAS\team\docs\a.md";
        assert_eq!(check(shared, r"\\nas\Team\img.png", true), Ok(()));
        assert_eq!(
            check(shared, r"\\nas\other\i.png", true),
            Err(Refused::Network)
        );
    }

    #[test]
    fn windows_devices() {
        let doc = r"C:\docs\a.md";
        for path in [
            r"\\.\pipe\x.png",
            r"\\?\C:\x.png",
            r"C:\docs\CON",
            r"C:\docs\nul.png",
            r"C:\docs\com1.png",
            r"C:\aux\x.png",
            r"C:\docs\x.png:stream",
        ] {
            assert_eq!(check(doc, path, true), Err(Refused::Device), "{path}");
        }
        for path in [
            r"C:\docs\console.png",
            r"C:\docs\com10.png",
            r"C:\docs\comb.png",
        ] {
            assert_eq!(check(doc, path, true), Ok(()), "{path}");
        }
    }

    #[test]
    fn markdown_extensions() {
        for name in ["a.md", "a.MD", "a.markdown", "a.mdown", "a.mkd"] {
            assert!(is_markdown(Path::new(name)), "{name}");
        }
        for name in ["a.mdx", "md", "a.txt", "a.md.exe"] {
            assert!(!is_markdown(Path::new(name)), "{name}");
        }
    }
}
