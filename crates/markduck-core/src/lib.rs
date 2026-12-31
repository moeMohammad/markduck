//! Markdown → safe HTML. Knows nothing about Tauri, windows or the file system.

mod escape;
mod highlight;
mod target;

use serde::Serialize;

pub use highlight::prewarm;
pub use target::{classify, Target};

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

pub fn render(bytes: &[u8], _options: &RenderOptions) -> Rendered {
    let text = String::from_utf8_lossy(bytes);
    let mut options = comrak::Options::default();
    options.extension.table = true;
    options.extension.strikethrough = true;
    options.extension.autolink = true;
    options.extension.tasklist = true;
    Rendered {
        html: ammonia::clean(&comrak::markdown_to_html(&text, &options)),
        ..Rendered::default()
    }
}
