//! Markdown → safe HTML. Knows nothing about Tauri, windows or the file system.
//!
//! `decode` → `parse` → `html` (with `highlight`, `images`, `raw_html`) → `sanitize`.
//! docs/ipc.md describes the markup that comes out.

mod decode;
mod dollars;
mod entities;
mod escape;
mod highlight;
mod html;
mod images;
mod mermaid;
mod outline;
mod parse;
mod raw_html;
mod sanitize;
mod target;

use std::panic::{catch_unwind, AssertUnwindSafe};

use serde::Serialize;

pub use highlight::prewarm;
pub use target::{classify, Target};

/// Above this many bytes of text, code is not highlighted.
const HIGHLIGHT_LIMIT: usize = 2_000_000;

const NOT_RENDERED: &str = "This document could not be rendered, so its source is shown.";

/// Maps a local image reference from the document (percent-decoded, never a
/// network path) to the URL the webview should request: `mdimg://localhost/…`
/// or `http://mdimg.localhost/…`. `None` drops the image and shows its description.
pub type ImageResolver<'a> = &'a dyn Fn(&str) -> Option<String>;

#[derive(Default)]
pub struct RenderOptions<'a> {
    pub allow_remote_images: bool,
    /// Without a resolver, local images are dropped.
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
    /// Images and diagrams held back because they are remote. Zero once remote
    /// images are allowed.
    pub remote_images: usize,
    pub has_math: bool,
    /// There is a diagram to draw, not only held back ones.
    pub has_mermaid: bool,
    pub notices: Vec<String>,
}

/// Renders a document. Never fails: whatever goes wrong, the text is shown.
pub fn render(bytes: &[u8], options: &RenderOptions) -> Rendered {
    let (text, notice) = decode::decode(bytes);
    let mut rendered = catch_unwind(AssertUnwindSafe(|| render_text(&text, options)))
        .ok()
        .flatten()
        .unwrap_or_else(|| Rendered {
            html: format!(
                "<div class=\"md-code\"><pre><code>{}</code></pre></div>",
                escape::escaped(&text)
            ),
            notices: vec![NOT_RENDERED.to_owned()],
            ..Rendered::default()
        });
    rendered.notices.extend(notice.map(str::to_owned));
    rendered
}

/// `None` if the document takes far too long to parse.
fn render_text(text: &str, options: &RenderOptions) -> Option<Rendered> {
    let arena = comrak::Arena::new();
    let root = parse::parse(&arena, text).ok()?;
    let images = images::Images::new(options.allow_remote_images, options.resolve_image);
    let mut unsafe_html = String::with_capacity(text.len() * 2);
    let highlight = text.len() <= HIGHLIGHT_LIMIT;
    let output = html::write(root, images, highlight, &mut unsafe_html).ok()?;

    let outline = output.outline.headings;
    Some(Rendered {
        html: sanitize::sanitize(&unsafe_html, options.allow_remote_images),
        title: outline.first().map(|heading| heading.text.clone()),
        outline,
        remote_images: output.images.blocked,
        has_math: output.has_math,
        has_mermaid: output.has_mermaid,
        notices: Vec::new(),
    })
}
