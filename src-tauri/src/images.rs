//! Serves the local images of a document through the `mdimg` scheme.

use std::{
    borrow::Cow,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use percent_encoding::{percent_decode_str, utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use tauri::http::{header, Request, Response, StatusCode};

use crate::{
    documents::{Documents, TabId},
    paths,
};

pub const SCHEME: &str = "mdimg";
const MAX_SIZE: u64 = 100 * 1024 * 1024;
/// Slashes are encoded too, or the webview would resolve `../` by itself.
const KEEP: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

/// The address for an image written as `target` in `document`. `None` if it
/// must not be requested at all.
pub fn url(tab: TabId, document: &Path, target: &str) -> Option<String> {
    let path = local(document, target)?;
    // A new address after the image changed makes a reload show the new one.
    let version = fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|time| format!("?v={}", time.as_millis()))
        .unwrap_or_default();
    let base = if cfg!(windows) {
        "http://mdimg.localhost"
    } else {
        "mdimg://localhost"
    };
    let target = utf8_percent_encode(target, KEEP);
    Some(format!("{base}/{tab}/{target}{version}"))
}

/// Images load by themselves, so unlike for links that the user clicks, the way
/// to the file is checked too.
fn local(document: &Path, target: &str) -> Option<PathBuf> {
    let path = paths::resolve(document, target).ok()?;
    (!paths::leads_away(document, &path)).then_some(path)
}

/// Reads files, so not for the main thread.
pub fn respond(documents: &Documents, request: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let image = parse(request.uri().path())
        .and_then(|(tab, target)| Some((documents.path(tab)?, target)))
        .and_then(|(document, target)| read(&document, &target));
    let response = Response::builder()
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        // An SVG is a document of its own; this keeps it a picture.
        .header(
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'; style-src 'unsafe-inline'",
        )
        // The address changes with the file.
        .header(header::CACHE_CONTROL, "private, max-age=3600");
    let response = match image {
        Some((kind, bytes)) => response
            .header(header::CONTENT_TYPE, kind)
            .body(Cow::Owned(bytes)),
        None => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Cow::Borrowed(&[][..])),
    };
    response.unwrap_or_default()
}

fn parse(path: &str) -> Option<(TabId, String)> {
    let (tab, target) = path.strip_prefix('/')?.split_once('/')?;
    let target = percent_decode_str(target).decode_utf8().ok()?;
    Some((tab.parse().ok()?, target.into_owned()))
}

fn read(document: &Path, target: &str) -> Option<(&'static str, Vec<u8>)> {
    let path = local(document, target)?;
    let extension = paths::extension(&path);
    if !matches!(
        extension.as_str(),
        "png" | "apng" | "jpg" | "jpeg" | "jfif" | "gif" | "webp" | "avif" | "bmp" | "ico" | "svg"
    ) {
        return None;
    }
    // Checked before opening, because opening a pipe waits for its other end.
    let metadata = fs::metadata(&path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_SIZE {
        return None;
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    File::open(&path)
        .ok()?
        .take(MAX_SIZE)
        .read_to_end(&mut bytes)
        .ok()?;
    let kind = if extension == "svg" {
        is_svg(&bytes).then_some("image/svg+xml")
    } else {
        // Whatever the name says; a PNG named .jpg is common and harmless.
        sniff(&bytes)
    }?;
    Some((kind, bytes))
}

fn sniff(bytes: &[u8]) -> Option<&'static str> {
    let at =
        |offset: usize, magic: &[u8]| bytes.get(offset..).is_some_and(|b| b.starts_with(magic));
    if at(0, b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if at(0, b"\xFF\xD8\xFF") {
        Some("image/jpeg")
    } else if at(0, b"GIF87a") || at(0, b"GIF89a") {
        Some("image/gif")
    } else if at(0, b"RIFF") && at(8, b"WEBP") {
        Some("image/webp")
    } else if at(4, b"ftyp")
        && [b"avif", b"avis", b"mif1", b"miaf"]
            .iter()
            .any(|b| at(8, *b))
    {
        Some("image/avif")
    } else if at(0, b"BM") {
        Some("image/bmp")
    } else if at(0, b"\0\0\x01\0") {
        Some("image/x-icon")
    } else {
        None
    }
}

/// The element may follow a declaration, comments and a doctype.
fn is_svg(bytes: &[u8]) -> bool {
    let start = &bytes[..bytes.len().min(16 * 1024)];
    let start = match start {
        // UTF-16 with a mark: the ASCII part is enough here.
        [0xFF, 0xFE, ..] | [0xFE, 0xFF, ..] => start.iter().copied().filter(|b| *b != 0).collect(),
        _ => start.to_vec(),
    };
    start.windows(4).any(|w| w == b"<svg") || start.windows(5).any(|w| w == b":svg ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::documents::Request as Open;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";
    const SVG: &str = "<?xml version='1.0'?><!-- x --><svg xmlns='http://www.w3.org/2000/svg'/>";

    #[test]
    fn address_survives_the_round_trip() {
        let document = Path::new("/docs/a.md");
        let url = url(7, document, "../img/ä b?.png").unwrap();
        assert!(!url.contains("../"), "{url}");
        let path = url.split_once("localhost").unwrap().1;
        assert_eq!(parse(path), Some((7, "../img/ä b?.png".into())));
    }

    #[test]
    fn network_images_get_no_address() {
        assert_eq!(url(1, Path::new("/docs/a.md"), "//server/x.png"), None);
        assert_eq!(url(1, Path::new("/docs/a.md"), r"\\server\x.png"), None);
    }

    #[test]
    fn address_changes_with_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let document = dir.path().join("a.md");
        fs::write(dir.path().join("x.png"), PNG).unwrap();
        let first = url(1, &document, "x.png").unwrap();
        assert_eq!(url(1, &document, "x.png").unwrap(), first);
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
        let file = File::options()
            .write(true)
            .open(dir.path().join("x.png"))
            .unwrap();
        file.set_modified(later).unwrap();
        assert_ne!(url(1, &document, "x.png").unwrap(), first);
    }

    #[test]
    fn serves_only_images() {
        let dir = tempfile::tempdir().unwrap();
        let document = dir.path().join("a.md");
        let write = |name: &str, bytes: &[u8]| fs::write(dir.path().join(name), bytes).unwrap();
        write("a.png", PNG);
        write("wrong.jpg", PNG);
        write("text.png", b"secret text");
        write("passwd", b"root");
        write("a.svg", SVG.as_bytes());
        write("html.svg", b"<html><script>");
        fs::create_dir(dir.path().join("dir.png")).unwrap();
        let kind = |target: &str| read(&document, target).map(|(kind, _)| kind);
        assert_eq!(kind("a.png"), Some("image/png"));
        assert_eq!(kind("wrong.jpg"), Some("image/png"));
        assert_eq!(kind("a.svg"), Some("image/svg+xml"));
        for bad in [
            "text.png", "passwd", "html.svg", "dir.png", "none.png", "a.md",
        ] {
            assert_eq!(kind(bad), None, "{bad}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_pipe_does_not_hang() {
        let dir = tempfile::tempdir().unwrap();
        let made = std::process::Command::new("mkfifo")
            .arg(dir.path().join("x.png"))
            .status();
        assert!(made.unwrap().success());
        assert!(read(&dir.path().join("a.md"), "x.png").is_none());
    }

    #[test]
    fn answers_requests() {
        let dir = tempfile::tempdir().unwrap();
        let document = dir.path().join("a.md");
        fs::write(&document, "").unwrap();
        fs::write(dir.path().join("x.svg"), SVG).unwrap();
        let _slot = crate::watcher::test_slot();
        let documents = Documents::new();
        documents.open(Open {
            paths: vec![document],
            ..Open::default()
        });
        let tab = documents.ready().0[0].tab;
        let get = |path: &str| {
            let request = Request::get(format!("mdimg://localhost{path}")).body(vec![]);
            respond(&documents, &request.unwrap())
        };
        let found = get(&format!("/{tab}/x.svg?v=1"));
        assert_eq!(found.status(), StatusCode::OK);
        assert_eq!(found.headers()["content-type"], "image/svg+xml");
        assert_eq!(found.headers()["x-content-type-options"], "nosniff");
        assert!(found.headers().contains_key("content-security-policy"));
        for bad in [format!("/{tab}/y.svg"), "/99/x.svg".into(), "/".into()] {
            assert_eq!(get(&bad).status(), StatusCode::NOT_FOUND, "{bad}");
        }
    }

    #[test]
    fn recognises_formats() {
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(sniff(b"RIFF\0\0\0\0WAVE"), None);
        assert_eq!(sniff(b"\0\0\0\x20ftypavif"), Some("image/avif"));
        assert_eq!(sniff(b"GIF89a"), Some("image/gif"));
        assert_eq!(sniff(b""), None);
    }
}
