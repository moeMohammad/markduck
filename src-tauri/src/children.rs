//! Starting other programs so that they outlive MarkDuck and see a normal environment.

use std::{
    io,
    process::{Command, Stdio},
};

/// Starts the program on its own. It keeps running when MarkDuck quits.
pub fn spawn(mut command: Command) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    clean_environment(&mut command);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Ctrl+C in the terminal that started MarkDuck should not reach it.
        command.process_group(0);
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // Waiting for it is what keeps it from becoming a zombie.
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Set for the bundled GTK by the AppImage's start script, or by us for WebKit.
#[cfg(target_os = "linux")]
const OURS: [&str; 14] = [
    "APPDIR",
    "APPIMAGE",
    "APPIMAGE_UUID",
    "ARGV0",
    "OWD",
    "GDK_BACKEND",
    "GDK_PIXBUF_MODULE_FILE",
    "GTK_DATA_PREFIX",
    "GTK_EXE_PREFIX",
    "GTK_IM_MODULE_FILE",
    "GTK_PATH",
    "GTK_THEME",
    "GSETTINGS_SCHEMA_DIR",
    "LD_PRELOAD",
];

/// Inside an AppImage the environment points into the image. Programs of the
/// system would then load its libraries, and often crash.
#[cfg(target_os = "linux")]
fn clean_environment(command: &mut Command) {
    let Some(image) = std::env::var_os("APPDIR").and_then(|dir| dir.into_string().ok()) else {
        return;
    };
    for (name, value) in std::env::vars_os() {
        let (Some(text), Some(plain)) = (name.to_str(), value.to_str()) else {
            continue;
        };
        if OURS.contains(&text) {
            command.env_remove(&name);
        } else if let Some(cleaned) = without_image(plain, &image) {
            if cleaned.is_empty() {
                command.env_remove(&name);
            } else {
                command.env(&name, cleaned);
            }
        }
    }
}

/// The colon-separated `value` without entries inside the image, or `None` if
/// it has none.
#[cfg(target_os = "linux")]
fn without_image(value: &str, image: &str) -> Option<String> {
    let image = image.trim_end_matches('/');
    let inside = |entry: &&str| {
        entry
            .strip_prefix(image)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    if image.is_empty() || !value.split(':').any(|entry| inside(&entry)) {
        return None;
    }
    let kept: Vec<_> = value
        .split(':')
        .filter(|entry| !entry.is_empty() && !inside(entry))
        .collect();
    Some(kept.join(":"))
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn removes_the_image_from_lists() {
        let image = "/tmp/.mount_MarkDuX";
        let clean = |value| without_image(value, image);
        assert_eq!(
            clean("/tmp/.mount_MarkDuX/usr/bin:/usr/bin:/bin").as_deref(),
            Some("/usr/bin:/bin")
        );
        assert_eq!(clean("/tmp/.mount_MarkDuX/usr/lib/").as_deref(), Some(""));
        assert_eq!(clean("/usr/bin:/bin"), None);
        assert_eq!(clean("/tmp/.mount_MarkDuX2/bin"), None);
        assert_eq!(without_image("/usr/bin", ""), None);
    }

    #[test]
    fn leaves_no_zombie() {
        spawn(Command::new("true")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let me = std::process::id().to_string();
        let zombies = std::fs::read_dir("/proc")
            .unwrap()
            .flatten()
            .filter_map(|entry| std::fs::read_to_string(entry.path().join("stat")).ok())
            .filter(|stat| {
                let rest: Vec<_> = stat.rsplit(')').next().unwrap().split(' ').collect();
                rest.get(1) == Some(&"Z") && rest.get(2) == Some(&me.as_str())
            });
        assert_eq!(zombies.count(), 0);
    }
}
