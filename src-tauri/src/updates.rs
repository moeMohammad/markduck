//! Looks for a newer release and installs it. docs/updates.md explains the ways.
//!
//! Everything happens here and not in the page, which has no network and may
//! only say "install" and "restart".

use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, MutexGuard,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::{app::Shared, ipc, window};

/// After the text is on screen, so that opening a file never competes with this.
const FIRST_LOOK: Duration = Duration::from_secs(3);
const INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
/// How often a window that stays open asks itself whether a day has passed.
const NAP: Duration = Duration::from_secs(60 * 60);
const CHECK_LIMIT: Duration = Duration::from_secs(30);
const DOWNLOAD_LIMIT: Duration = Duration::from_secs(30 * 60);

/// How this copy of MarkDuck was installed, and so how it can be replaced.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Installation {
    /// The name of the matching file in latest.json.
    target: &'static str,
    when: When,
    /// What a restart starts. Remembered, because the system reports the path of a
    /// running program differently once its file has been replaced.
    program: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Each system uses only some of them.
#[allow(dead_code)]
enum When {
    /// The files can be replaced under the running program.
    Now,
    /// Windows locks the files of a running program.
    AtExit,
    /// Needs the password of an administrator, which nobody should be asked for
    /// out of the blue.
    OnRequest,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Next {
    version: String,
    /// It runs from the next start on. Otherwise the reader has to ask for it.
    installed: bool,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Outcome {
    Installed,
    Cancelled,
    Failed { message: String },
}

pub struct Updates {
    installation: Option<Installation>,
    /// Held while looking and installing, so that there is only one at a time.
    work: Mutex<()>,
    installed: Mutex<Option<String>>,
    /// Downloaded and verified, for `When::AtExit`.
    waiting: Mutex<Option<(serde_json::Value, Vec<u8>)>>,
    restart: AtomicBool,
    started: AtomicBool,
}

impl Updates {
    pub fn new() -> Self {
        // Tests drive the app this way, and count every connection it makes.
        let automated = std::env::var_os("TAURI_WEBVIEW_AUTOMATION").is_some();
        Self {
            installation: (!automated).then(Installation::current).flatten(),
            work: Mutex::default(),
            installed: Mutex::default(),
            waiting: Mutex::default(),
            restart: AtomicBool::new(false),
            started: AtomicBool::new(false),
        }
    }

    /// Whether this copy can be updated at all.
    pub fn possible(&self) -> bool {
        self.installation.is_some()
    }

    pub fn next(&self, found: Option<&str>) -> Option<Next> {
        let installed = lock(&self.installed).clone();
        let next = |version, installed| Next { version, installed };
        installed
            .map(|version| next(version, true))
            .or_else(|| Some(next(found?.to_owned(), false)))
    }
}

/// Starts to look for updates, now and then, for as long as the app runs. Only the
/// first call does something.
pub fn start(app: &AppHandle) {
    let shared = app.state::<Shared>();
    if !shared.updates.possible() || shared.updates.started.swap(true, Ordering::AcqRel) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_LOOK);
        loop {
            look(&app);
            std::thread::sleep(NAP);
        }
    });
}

/// Switches the search on or off. Switched on, it starts at once.
pub fn set_automatic(app: &AppHandle, automatic: bool) {
    let shared = app.state::<Shared>();
    shared.store.change(|data| data.set_updates(automatic));
    ipc::settings_changed(app);
    if automatic && shared.updates.possible() {
        let app = app.clone();
        std::thread::spawn(move || look(&app));
    }
}

/// Does nothing if it is switched off, was done within a day, or has succeeded.
fn look(app: &AppHandle) {
    let shared = app.state::<Shared>();
    let Some(installation) = &shared.updates.installation else {
        return;
    };
    let _work = lock(&shared.updates.work);
    let due = shared
        .store
        .read(|data| data.updates() && is_due(data.update_checked(), now()));
    if !due || lock(&shared.updates.installed).is_some() {
        return;
    }
    let result = tauri::async_runtime::block_on(async {
        // Fails without a network. The next start then tries again.
        let update = find(app, installation).await?;
        let version = update.as_ref().map(|update| update.version.clone());
        let result = match update {
            Some(update) if installation.when != When::OnRequest => {
                fetch(app, installation, update).await.map(drop)
            }
            _ => {
                shared.store.change(|data| data.set_found_update(version));
                Ok(())
            }
        };
        // Not before the download, which ends when the reader quits and has to start
        // over then. But also after an error, which another one would only repeat.
        shared.store.change(|data| data.set_update_checked(now()));
        result
    });
    match result {
        Ok(()) => ipc::settings_changed(app),
        Err(error) => eprintln!("markduck: could not update: {error}"),
    }
}

/// Installs the update that `look` has found, because the reader asked for it.
/// Blocks until that is done.
pub fn install_found(app: &AppHandle) -> Outcome {
    let shared = app.state::<Shared>();
    let Some(installation) = &shared.updates.installation else {
        return Outcome::Cancelled;
    };
    let _work = lock(&shared.updates.work);
    let result = tauri::async_runtime::block_on(async {
        match find(app, installation).await? {
            Some(update) => fetch(app, installation, update).await,
            None => {
                // Withdrawn in the meantime.
                shared.store.change(|data| data.set_found_update(None));
                Ok(false)
            }
        }
    });
    ipc::settings_changed(app);
    match result {
        Ok(true) => {
            shared.store.change(|data| data.set_found_update(None));
            Outcome::Installed
        }
        Ok(false) => Outcome::Cancelled,
        Err(error) => {
            eprintln!("markduck: could not update: {error}");
            Outcome::Failed {
                message: "The update could not be installed. You can also download it from the \
                          releases page."
                    .into(),
            }
        }
    }
}

type Error = Box<dyn std::error::Error + Send + Sync>;

/// The addresses and the key that every download must be signed with are in
/// tauri.conf.json.
async fn find(app: &AppHandle, installation: &Installation) -> Result<Option<Update>, Error> {
    let updater = app
        .updater_builder()
        .target(installation.target)
        .timeout(CHECK_LIMIT)
        .build()?;
    let mut update = updater.check().await?;
    if let Some(update) = &mut update {
        update.timeout = Some(DOWNLOAD_LIMIT);
    }
    Ok(update)
}

/// Returns whether it is installed now.
async fn fetch(
    app: &AppHandle,
    installation: &Installation,
    update: Update,
) -> Result<bool, Error> {
    let bytes = update.download(|_, _| {}, || {}).await?;
    let done = install(app, installation, &update, bytes)?;
    if done {
        *lock(&app.state::<Shared>().updates.installed) = Some(update.version);
    }
    Ok(done)
}

/// Returns whether it was done; asked for a password, people may change their mind.
/// The signature of `bytes` has been checked.
#[cfg(target_os = "linux")]
fn install(
    app: &AppHandle,
    installation: &Installation,
    _update: &Update,
    bytes: Vec<u8>,
) -> Result<bool, Error> {
    use linux::{program_in, replace};
    let program = &installation.program;
    match installation.target {
        linux::APPIMAGE => replace(program, &bytes)?,
        linux::BINARY => replace(program, &program_in(&bytes)?)?,
        package => return linux::install_package(&app.path().app_cache_dir()?, package, &bytes),
    }
    Ok(true)
}

#[cfg(target_os = "macos")]
fn install(
    _app: &AppHandle,
    _installation: &Installation,
    update: &Update,
    bytes: Vec<u8>,
) -> Result<bool, Error> {
    update.install(bytes)?;
    Ok(true)
}

#[cfg(windows)]
fn install(
    app: &AppHandle,
    _installation: &Installation,
    update: &Update,
    bytes: Vec<u8>,
) -> Result<bool, Error> {
    *lock(&app.state::<Shared>().updates.waiting) = Some((update.raw_json.clone(), bytes));
    Ok(true)
}

/// Quits, and starts the new version with the same files.
pub fn restart(app: &AppHandle) {
    app.state::<Shared>()
        .updates
        .restart
        .store(true, Ordering::Release);
    // Closing rather than exiting lets the window's size be saved.
    if let Some(window) = window::main(app) {
        let _ = window.close();
    }
}

/// The last thing before the process ends.
pub fn at_exit(app: &AppHandle) {
    let shared = app.state::<Shared>();
    let updates = &shared.updates;
    let Some(installation) = &updates.installation else {
        return;
    };
    let restart = updates.restart.load(Ordering::Acquire);
    let files = if restart {
        shared.documents.open_files()
    } else {
        Vec::new()
    };
    // Someone may have switched it off after the download.
    let wanted = restart || shared.store.read(|data| data.updates());
    let waiting = lock(&updates.waiting).take().filter(|_| wanted);
    if let Some((manifest, bytes)) = waiting {
        // Ends the process if it succeeds. The installer starts the new version.
        if let Err(error) = run_installer(app, installation, manifest, &bytes, restart, &files) {
            eprintln!("markduck: could not update: {error}");
        }
    }
    if restart {
        // Or the new process would hand its files to this one and end.
        tauri_plugin_single_instance::destroy(app);
        if let Err(error) = crate::children::spawn(start_command(&installation.program, &files)) {
            eprintln!("markduck: could not start again: {error}");
        }
    }
}

fn run_installer(
    app: &AppHandle,
    installation: &Installation,
    manifest: serde_json::Value,
    bytes: &[u8],
    restart: bool,
    files: &[PathBuf],
) -> Result<(), Error> {
    let mut builder = app
        .updater_builder()
        .target(installation.target)
        .restart_after_install(false);
    if restart {
        builder = builder.installer_args(restart_arguments(files));
    }
    if let Some(update) = builder.build()?.restore_update(manifest)? {
        update.install(bytes)?;
    }
    Ok(())
}

/// What makes the NSIS installer start MarkDuck. The plugin would pass on the
/// arguments of this process, but other files may be open by now.
///
/// The `--` has to be there: NSIS takes the quotes off a value that begins with one,
/// and a path with spaces would fall apart.
fn restart_arguments(files: &[PathBuf]) -> Vec<std::ffi::OsString> {
    let mut arguments = vec!["/R".into(), "/ARGS".into(), "--".into()];
    for file in files {
        let mut quoted = std::ffi::OsString::from("\"");
        quoted.push(file);
        quoted.push("\"");
        arguments.push(quoted);
    }
    arguments
}

fn start_command(program: &Path, files: &[PathBuf]) -> std::process::Command {
    use std::process::Command;
    if cfg!(target_os = "macos") {
        // An app started without Launch Services gets no "opened" events.
        // -n, since this process still counts as running.
        let mut command = Command::new("/usr/bin/open");
        command.arg("-n").arg("-a").arg(program).args(files);
        command
    } else {
        let mut command = Command::new(program);
        command.arg("--").args(files);
        command
    }
}

impl Installation {
    /// `None` for a copy that someone else takes care of, such as one that was
    /// built from source or cannot be written.
    #[cfg(target_os = "linux")]
    fn current() -> Option<Self> {
        linux::installation(crate::appimage::current(), &std::env::current_exe().ok()?)
    }

    #[cfg(target_os = "macos")]
    fn current() -> Option<Self> {
        let program = std::env::current_exe().ok()?;
        let bundle = program.ancestors().nth(3)?;
        if bundle.extension()? != "app"
            // Started from the disk image, or moved away by Gatekeeper.
            || bundle.starts_with("/Volumes")
            || bundle.components().any(|part| part.as_os_str() == "AppTranslocation")
        {
            return None;
        }
        let replaceable = is_writable(bundle) && is_writable(bundle.parent()?);
        Some(Self {
            target: "darwin-universal",
            when: if replaceable {
                When::Now
            } else {
                When::OnRequest
            },
            program: bundle.to_path_buf(),
        })
    }

    #[cfg(windows)]
    fn current() -> Option<Self> {
        let program = std::env::current_exe().ok()?;
        // Only our installer leaves this next to the program.
        program
            .with_file_name("uninstall.exe")
            .exists()
            .then_some(Self {
                target: "windows-x86_64",
                when: When::AtExit,
                program,
            })
    }
}

#[cfg(unix)]
fn is_writable(path: &Path) -> bool {
    rustix::fs::access(path, rustix::fs::Access::WRITE_OK).is_ok()
}

#[cfg(target_os = "linux")]
mod linux {
    use std::{
        ffi::OsString,
        fs,
        io::{self, Read, Write},
        os::unix::fs::{DirBuilderExt, PermissionsExt},
        path::{Path, PathBuf},
        process::Command,
    };

    use super::{is_writable, Error, Installation, When};

    pub const APPIMAGE: &str = "linux-x86_64-appimage";
    pub const BINARY: &str = "linux-x86_64-binary";
    const RPM: &str = "linux-x86_64-rpm";
    const DEB: &str = "linux-x86_64-deb";

    pub fn installation(appimage: Option<PathBuf>, program: &Path) -> Option<Installation> {
        let (target, when, program) = match appimage {
            // Renaming over a symbolic link would replace the link.
            Some(image) => (APPIMAGE, When::Now, image.canonicalize().ok()?),
            None => {
                let prefix = program.parent()?.parent()?;
                // Written by our packages and by packaging/install-local.sh. A copy
                // without it was put there by someone else, who will also update it.
                let marker = fs::read_to_string(prefix.join("share/markduck/package")).ok()?;
                let (target, when) = match marker.trim() {
                    "rpm" => (RPM, When::OnRequest),
                    "deb" => (DEB, When::OnRequest),
                    "binary" => (BINARY, When::Now),
                    _ => return None,
                };
                (target, when, program.to_path_buf())
            }
        };
        (when == When::OnRequest || is_writable(program.parent()?)).then_some(Installation {
            target,
            when,
            program,
        })
    }

    /// The running program keeps the old file, which has no name from then on.
    pub fn replace(program: &Path, bytes: &[u8]) -> io::Result<()> {
        let mut name = OsString::from(".");
        name.push(program.file_name().unwrap_or_default());
        name.push(".new");
        let new = program.with_file_name(name);
        let result = (|| {
            let mut file = fs::File::create(&new)?;
            file.write_all(bytes)?;
            file.set_permissions(fs::metadata(program)?.permissions())?;
            file.sync_all()?;
            fs::rename(&new, program)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&new);
        }
        result
    }

    pub fn program_in(archive: &[u8]) -> io::Result<Vec<u8>> {
        let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(archive));
        for entry in archive.entries()? {
            let mut entry = entry?;
            if entry.path()? == Path::new("markduck") && entry.header().entry_type().is_file() {
                let mut program = Vec::new();
                entry.read_to_end(&mut program)?;
                return Ok(program);
            }
        }
        Err(io::Error::other("there is no program in the archive"))
    }

    /// Returns false when the question for the password was dismissed.
    pub fn install_package(cache: &Path, target: &str, bytes: &[u8]) -> Result<bool, Error> {
        let folder = cache.join("update");
        // For us alone: the package manager reads this file as root.
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(cache)?;
        fs::DirBuilder::new().mode(0o700).create(&folder)?;
        let (file, command): (_, &[&str]) = match target {
            // Fedora's rpm refuses packages without a signature of its own kind. Ours
            // has been checked already.
            RPM => ("markduck.rpm", &["rpm", "-U", "--nosignature"]),
            DEB => ("markduck.deb", &["apt-get", "install", "-y"]),
            _ => return Err(format!("no package manager for {target}").into()),
        };
        let file = folder.join(file);
        fs::write(&file, bytes)?;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600))?;
        let output = Command::new("pkexec").args(command).arg(&file).output();
        let _ = fs::remove_dir_all(&folder);
        let output = output.map_err(|error| format!("pkexec: {error}"))?;
        match output.status.code() {
            Some(0) => Ok(true),
            // What pkexec says when its dialog is closed.
            Some(126) => Ok(false),
            _ => Err(String::from_utf8_lossy(&output.stderr).trim().into()),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn prefix(marker: Option<&str>) -> (tempfile::TempDir, PathBuf) {
            let dir = tempfile::tempdir().unwrap();
            fs::create_dir_all(dir.path().join("share/markduck")).unwrap();
            fs::create_dir_all(dir.path().join("bin")).unwrap();
            let program = dir.path().join("bin/markduck");
            fs::write(&program, "old").unwrap();
            if let Some(marker) = marker {
                fs::write(dir.path().join("share/markduck/package"), marker).unwrap();
            }
            (dir, program)
        }

        #[test]
        fn tells_installations_apart() {
            let of = |marker| {
                let (_dir, program) = prefix(marker);
                installation(None, &program).map(|found| (found.target, found.when))
            };
            assert_eq!(of(Some("rpm\n")), Some((RPM, When::OnRequest)));
            assert_eq!(of(Some("deb\n")), Some((DEB, When::OnRequest)));
            assert_eq!(of(Some("binary\n")), Some((BINARY, When::Now)));
            assert_eq!(of(Some("something else")), None);
            assert_eq!(of(None), None, "built from source");
        }

        #[test]
        fn an_appimage_is_found_behind_a_link() {
            let (dir, image) = prefix(None);
            let link = dir.path().join("link");
            std::os::unix::fs::symlink(&image, &link).unwrap();
            let found = installation(Some(link), Path::new("/tmp/.mount_x/usr/bin/markduck"));
            let found = found.unwrap();
            assert_eq!(found.target, APPIMAGE);
            assert_eq!(found.program, image.canonicalize().unwrap());
        }

        #[test]
        fn a_folder_that_cannot_be_written_rules_it_out() {
            let (dir, program) = prefix(Some("binary"));
            let bin = dir.path().join("bin");
            fs::set_permissions(&bin, fs::Permissions::from_mode(0o555)).unwrap();
            // Root may write anywhere, as in a container.
            if !is_writable(&bin) {
                assert_eq!(installation(None, &program), None);
            }
            fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
        }

        #[test]
        fn replacing_keeps_permissions_and_leaves_nothing() {
            let (dir, program) = prefix(None);
            fs::set_permissions(&program, fs::Permissions::from_mode(0o750)).unwrap();
            replace(&program, b"new").unwrap();
            assert_eq!(fs::read(&program).unwrap(), b"new");
            let mode = fs::metadata(&program).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o750);
            assert_eq!(fs::read_dir(dir.path().join("bin")).unwrap().count(), 1);

            let missing = dir.path().join("bin/missing");
            assert!(replace(&missing, b"new").is_err());
            assert_eq!(fs::read_dir(dir.path().join("bin")).unwrap().count(), 1);
        }

        #[test]
        fn takes_only_the_program_out_of_the_archive() {
            let pack = |files: &[(&str, &[u8])]| {
                let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
                let mut tar = tar::Builder::new(gz);
                for (name, content) in files {
                    let mut header = tar::Header::new_gnu();
                    header.set_size(content.len() as u64);
                    header.set_mode(0o755);
                    tar.append_data(&mut header, name, *content).unwrap();
                }
                tar.into_inner().unwrap().finish().unwrap()
            };
            let archive = pack(&[("LICENSE", b"text"), ("markduck", b"program")]);
            assert_eq!(program_in(&archive).unwrap(), b"program");
            assert!(program_in(&pack(&[("other/markduck", b"x")])).is_err());
            assert!(program_in(b"not an archive").is_err());
        }
    }
}

fn is_due(checked: u64, now: u64) -> bool {
    // A time in the future comes from a clock that was wrong.
    checked > now || now - checked >= INTERVAL.as_secs()
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_once_a_day() {
        let day = INTERVAL.as_secs();
        assert!(is_due(0, 1_800_000_000));
        assert!(!is_due(1_800_000_000, 1_800_000_000));
        assert!(!is_due(1_800_000_000, 1_800_000_000 + day - 1));
        assert!(is_due(1_800_000_000, 1_800_000_000 + day));
        assert!(is_due(1_800_000_001, 1_800_000_000));
    }

    #[test]
    fn what_is_installed_hides_what_was_found() {
        let updates = Updates::new();
        assert_eq!(updates.next(None), None);
        let next = updates.next(Some("2.0.0")).unwrap();
        assert!(!next.installed);
        *lock(&updates.installed) = Some("2.1.0".into());
        let next = updates.next(Some("2.0.0")).unwrap();
        assert!(next.installed && next.version == "2.1.0");
    }

    #[test]
    fn the_installer_gets_every_file_in_quotes() {
        let files = [PathBuf::from("C:\\a b.md"), PathBuf::from("C:\\c.md")];
        assert_eq!(
            restart_arguments(&files),
            ["/R", "/ARGS", "--", "\"C:\\a b.md\"", "\"C:\\c.md\""]
        );
    }

    /// A wrong key would only show when nobody can update any more.
    #[test]
    fn the_configuration_is_strict() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let updater = &config["plugins"]["updater"];
        assert_eq!(updater["requireSignedVersion"], true);
        assert!(updater["pubkey"].as_str().unwrap().len() > 100);
        let endpoints = updater["endpoints"].as_array().unwrap();
        assert!(endpoints
            .iter()
            .all(|url| url.as_str().unwrap().starts_with("https://github.com/")));
        for option in [
            "dangerousInsecureTransportProtocol",
            "dangerousAcceptInvalidCerts",
            "dangerousAcceptInvalidHostnames",
            "allowDowngrades",
        ] {
            assert!(updater[option].is_null(), "{option}");
        }
    }
}
