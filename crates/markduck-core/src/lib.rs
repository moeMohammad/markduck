//! Markdown → safe HTML. Knows nothing about Tauri, windows or the file system.

use serde::Serialize;

/// Maps a local image reference from the document (percent-decoded, never a
/// network path) to the URL the webview should request. `None` drops the image.
pub type ImageResolver<'a> = &'a dyn Fn(&str) -> Option<String>;

#[derive(Default)]
pub struct RenderOptions<'a> {
    pub allow_remote_images: bool,
    pub resolve_image: Option<ImageResolver<'a>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Heading {
    pub level: u8,
    pub text: String,
    /// Element id in the HTML, including the `md-` prefix.
    pub id: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rendered {
    pub html: String,
    pub outline: Vec<Heading>,
    pub title: Option<String>,
    pub remote_images: usize,
    pub has_math: bool,
    pub has_mermaid: bool,
    pub notices: Vec<String>,
}

/// Where a link or image reference points. Shared by the renderer and the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// `#heading`, percent-decoded, without the `#`.
    Fragment(String),
    /// `http:`, `https:` or `mailto:`, unchanged.
    External(String),
    /// A path on this machine, percent-decoded; may be relative.
    Local {
        path: String,
        fragment: Option<String>,
    },
    /// `\\server\share`, `//server/…`, `file://server/…`. Never touched.
    Network(String),
    /// Any other scheme. Does nothing.
    Unsupported(String),
}

pub fn classify(_href: &str) -> Target {
    todo!()
}

pub fn render(_bytes: &[u8], _options: &RenderOptions) -> Rendered {
    Rendered::default()
}
