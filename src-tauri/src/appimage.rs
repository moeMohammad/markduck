//! "Add to file manager". An AppImage has no installer, so MarkDuck writes its
//! desktop entry itself, and only when asked.

use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

use crate::{children, desktop_entry, editor, store::write_atomically};

const ID: &str = "io.github.moemohammad.markduck";
const ICON: &[u8] = include_bytes!("../icons/128x128@2x.png");

pub struct Integration {
    image: PathBuf,
    /// `~/.local/share`, or wherever XDG_DATA_HOME says.
    data: PathBuf,
}

/// The AppImage that this program runs from.
pub fn current() -> Option<PathBuf> {
    image_of(
        &std::env::current_exe().ok()?,
        std::env::var_os("APPDIR")?.as_ref(),
        std::env::var_os("APPIMAGE")?.into(),
    )
}

/// The variables alone prove nothing: a terminal inside another AppImage hands its
/// own on to everything that is started from it.
fn image_of(program: &Path, mounted: &Path, image: PathBuf) -> Option<PathBuf> {
    let inside = program
        .canonicalize()
        .ok()?
        .starts_with(mounted.canonicalize().ok()?);
    (inside && image.is_absolute()).then_some(image)
}

impl Integration {
    /// `None` when this is not an AppImage.
    pub fn current() -> Option<Self> {
        let absolute = |name| {
            std::env::var_os(name)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        };
        Some(Self {
            image: current()?,
            data: absolute("XDG_DATA_HOME")
                .or_else(|| Some(absolute("HOME")?.join(".local/share")))?,
        })
    }

    pub fn is_registered(&self) -> bool {
        self.entry().exists()
    }

    pub fn register(&self) -> io::Result<()> {
        let text = entry_text(&self.image)
            .ok_or_else(|| io::Error::other("its path cannot be written to a desktop entry"))?;
        write_atomically(&self.icon(), ICON)?;
        write_atomically(&self.entry(), text.as_bytes())?;
        self.announce();
        Ok(())
    }

    pub fn unregister(&self) -> io::Result<()> {
        for path in [self.entry(), self.icon()] {
            match fs::remove_file(path) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
        }
        self.announce();
        Ok(())
    }

    /// Corrects the entry after the AppImage was moved or replaced.
    pub fn refresh(&self) {
        if let Ok(current) = fs::read_to_string(self.entry()) {
            if entry_text(&self.image).is_some_and(|wanted| wanted != current) {
                let _ = self.register();
            }
        }
    }

    fn entry(&self) -> PathBuf {
        self.data.join(format!("applications/{ID}.desktop"))
    }

    fn icon(&self) -> PathBuf {
        self.data
            .join(format!("icons/hicolor/256x256/apps/{ID}.png"))
    }

    /// The tool only rebuilds a cache of who can open what; it sets no defaults.
    fn announce(&self) {
        if let Some(tool) = editor::find_program("update-desktop-database".as_ref()) {
            let mut command = Command::new(tool);
            command.arg("-q").arg(self.data.join("applications"));
            let _ = children::spawn(command);
        }
    }
}

fn entry_text(image: &Path) -> Option<String> {
    let exec = desktop_entry::quote(image.to_str()?)?;
    Some(format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=MarkDuck\n\
         GenericName=Markdown Reader\n\
         Comment=Read Markdown files\n\
         Exec={exec} %F\n\
         Icon={ID}\n\
         Terminal=false\n\
         Categories=Utility;\n\
         MimeType=text/markdown;\n\
         StartupNotify=true\n\
         StartupWMClass=markduck\n"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_appimage_is_not_taken_for_ours() {
        let dir = tempfile::tempdir().unwrap();
        let [ours, theirs] = ["ours", "theirs"].map(|name| {
            let folder = dir.path().join(name);
            fs::create_dir(&folder).unwrap();
            folder
        });
        let program = ours.join("markduck");
        fs::write(&program, "").unwrap();
        let image = || PathBuf::from("/a.AppImage");
        assert_eq!(image_of(&program, &ours, image()), Some(image()));
        assert_eq!(image_of(&program, &theirs, image()), None);
        assert_eq!(image_of(&program, &ours, "a.AppImage".into()), None);
    }

    #[test]
    fn registers_moves_and_unregisters() {
        let dir = tempfile::tempdir().unwrap();
        let at = |image: &str| Integration {
            image: image.into(),
            data: dir.path().join("share"),
        };
        let first = at("/home/me/My Apps/MarkDuck.AppImage");
        assert!(!first.is_registered());
        first.refresh();
        assert!(!first.is_registered(), "only ever on request");

        first.register().unwrap();
        assert!(first.is_registered());
        let text = fs::read_to_string(first.entry()).unwrap();
        assert!(text.contains("\nExec=\"/home/me/My Apps/MarkDuck.AppImage\" %F\n"));
        assert!(text.contains("\nMimeType=text/markdown;\n"));
        let entry = desktop_entry::Entry::parse(&text).unwrap();
        assert_eq!(
            entry.command(Path::new("/a.md")).unwrap(),
            ["/home/me/My Apps/MarkDuck.AppImage", "/a.md"]
        );

        let moved = at("/opt/100% $x/MarkDuck.AppImage");
        moved.refresh();
        let entry =
            desktop_entry::Entry::parse(&fs::read_to_string(moved.entry()).unwrap()).unwrap();
        assert_eq!(
            entry.command(Path::new("/a.md")).unwrap()[0],
            "/opt/100% $x/MarkDuck.AppImage"
        );

        moved.unregister().unwrap();
        assert!(!moved.is_registered() && !moved.icon().exists());
        moved.unregister().unwrap();
    }
}
