#![allow(dead_code)] // Each test file uses a part of this.

use std::path::{Path, PathBuf};

use markduck_core::{render, RenderOptions, Rendered};

pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// All `.md` files directly in a folder of `fixtures/`, by name.
pub fn documents(folder: &str) -> Vec<(String, Vec<u8>)> {
    let mut documents: Vec<_> = std::fs::read_dir(fixtures().join(folder))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "md"))
        .map(|path| {
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read(path).unwrap())
        })
        .collect();
    documents.sort();
    documents
}

/// Resolves local images as the app does, and checks what it is asked for.
pub fn resolve(path: &str) -> Option<String> {
    let normalised = path.replace('\\', "/");
    assert!(
        !normalised.starts_with("//") && !normalised.starts_with("/??/"),
        "asked to resolve the network path {path}"
    );
    let encoded: String = path
        .bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'-' | b'_' => char::from(b).into(),
            _ => format!("%{b:02X}"),
        })
        .collect();
    Some(format!("mdimg://localhost/1/{encoded}"))
}

pub fn rendered(bytes: &[u8], allow_remote_images: bool) -> Rendered {
    render(
        bytes,
        &RenderOptions {
            allow_remote_images,
            resolve_image: Some(&resolve),
        },
    )
}
