//! Decides what a click on a link does. Acting on it is up to `ipc`.

use std::{
    fs,
    path::{Path, PathBuf},
};

use markduck_core::{classify, Target};
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use tauri::Url;

use crate::paths::{self, Refused};

#[derive(Debug, PartialEq, Eq)]
pub enum Follow {
    /// Element id in the document that contains the link.
    Fragment(String),
    Document {
        path: PathBuf,
        /// Element id in that document.
        fragment: Option<String>,
    },
    /// Shown in the file manager. Never opened, as it may be a program.
    Reveal(PathBuf),
    Browser(String),
    Nothing,
    Failed(String),
}

pub fn decide(document: &Path, href: &str) -> Follow {
    match classify(href) {
        Target::Fragment(fragment) => Follow::Fragment(id(&fragment)),
        Target::External(url) => match address(&url) {
            Some(url) => Follow::Browser(url),
            None => Follow::Failed("This link is not a valid address.".into()),
        },
        Target::Unsupported(_) => Follow::Nothing,
        Target::Network(_) => network(),
        Target::Local { path, fragment } => match paths::resolve(document, &path) {
            Ok(path) => local(document, path, fragment),
            Err(Refused::Network) => network(),
            Err(Refused::Device) => Follow::Failed("This link does not lead to a file.".into()),
        },
    }
}

fn local(document: &Path, path: PathBuf, fragment: Option<String>) -> Follow {
    let Ok(metadata) = fs::metadata(&path) else {
        return Follow::Failed(format!("“{}” does not exist.", paths::name(&path)));
    };
    if !metadata.is_file() || !paths::is_markdown(&path) {
        return Follow::Reveal(path);
    }
    let fragment = fragment.map(|fragment| id(&fragment));
    match fragment {
        Some(fragment) if paths::key(&path) == paths::key(document) => Follow::Fragment(fragment),
        fragment => Follow::Document { path, fragment },
    }
}

/// The address in the form that the UI shows on hover, so that no other program
/// can read the document's spelling differently.
fn address(text: &str) -> Option<String> {
    let mut url = Url::parse(text).ok()?;
    if url.scheme() == "mailto" {
        // Some mail programs also take `attach`, which names a file to send.
        let fields: Vec<_> = url
            .query_pairs()
            .filter(|(name, _)| {
                ["to", "cc", "bcc", "subject", "body"].contains(&name.to_ascii_lowercase().as_str())
            })
            .map(|(name, value)| {
                // Not `query_pairs_mut`, whose `+` for a space mail programs show as is.
                let value = utf8_percent_encode(&value, NON_ALPHANUMERIC);
                format!("{}={value}", name.to_ascii_lowercase())
            })
            .collect();
        let fields = fields.join("&");
        url.set_query(Some(fields.as_str()).filter(|fields| !fields.is_empty()));
    } else if !url.has_host() {
        return None;
    }
    Some(url.into())
}

fn network() -> Follow {
    Follow::Failed("This link leads to a network location, which MarkDuck does not open.".into())
}

/// Ids from the document carry this prefix to keep them apart from the app's own.
fn id(fragment: &str) -> String {
    format!("md-{fragment}")
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture {
        _dir: tempfile::TempDir,
        root: PathBuf,
    }

    impl Fixture {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let root = dunce::canonicalize(dir.path()).unwrap();
            for name in ["a.md", "b c.markdown", "run.sh", "x.pdf"] {
                fs::write(root.join(name), "").unwrap();
            }
            fs::create_dir(root.join("folder.md")).unwrap();
            Self { _dir: dir, root }
        }

        fn follow(&self, href: &str) -> Follow {
            decide(&self.root.join("a.md"), href)
        }
    }

    #[test]
    fn fragments() {
        let f = Fixture::new();
        assert_eq!(f.follow("#usage"), Follow::Fragment("md-usage".into()));
        assert_eq!(f.follow("a.md#usage"), Follow::Fragment("md-usage".into()));
    }

    #[test]
    fn markdown_opens_here() {
        let f = Fixture::new();
        assert_eq!(
            f.follow("b%20c.markdown#x"),
            Follow::Document {
                path: f.root.join("b c.markdown"),
                fragment: Some("md-x".into())
            }
        );
        assert_eq!(
            f.follow("./a.md"),
            Follow::Document {
                path: f.root.join("a.md"),
                fragment: None
            }
        );
    }

    #[test]
    fn other_files_are_only_shown() {
        let f = Fixture::new();
        for name in ["run.sh", "x.pdf", "folder.md"] {
            assert_eq!(f.follow(name), Follow::Reveal(f.root.join(name)));
        }
    }

    #[test]
    fn web_and_mail_leave_the_app() {
        let f = Fixture::new();
        for url in ["https://example.com/a?b#c", "mailto:a@example.com"] {
            assert_eq!(f.follow(url), Follow::Browser(url.into()));
        }
    }

    #[test]
    fn addresses_leave_in_one_clear_spelling() {
        let address = |text| address(text).unwrap_or_default();
        assert_eq!(address(r"HTTPS:\\a.test\x"), "https://a.test/x");
        assert_eq!(address("http:a.test"), "http://a.test/");
        assert_eq!(address("https://"), "");
        assert_eq!(
            address("mailto:a@b.test?attach=/etc/passwd&Subject=a b&x=1"),
            "mailto:a@b.test?subject=a%20b"
        );
        assert_eq!(address("mailto:a@b.test?attach=x"), "mailto:a@b.test");
    }

    #[test]
    fn nothing_else_works() {
        let f = Fixture::new();
        assert_eq!(f.follow("javascript:alert(1)"), Follow::Nothing);
        assert_eq!(f.follow("vscode://file/x"), Follow::Nothing);
        for href in [
            "//server/share/x.md",
            r"\\server\share\x.md",
            "file://server/x.md",
        ] {
            assert_eq!(f.follow(href), network(), "{href}");
        }
        assert_eq!(
            f.follow("none.md"),
            Follow::Failed("“none.md” does not exist.".into())
        );
    }
}
