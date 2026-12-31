//! No document may hang or crash the app.

#[path = "common/slow.rs"]
mod slow;

use std::time::{Duration, Instant};

use ego_tree::iter::Edge;
use markduck_core::{render, RenderOptions};

/// Far more than any of them needs, but much less than something quadratic would.
const LIMIT: Duration = Duration::from_secs(8);

#[test]
fn slow_documents() {
    for (name, text) in slow::documents(100_000) {
        let start = Instant::now();
        let rendered = render(text.as_bytes(), &RenderOptions::default());
        let time = start.elapsed();
        assert!(
            rendered.notices.is_empty(),
            "{name}: {:?}",
            rendered.notices
        );
        assert!(time < LIMIT, "{name} took {time:?}");
        assert!(depth(&rendered.html) < 300, "{name}");
        // Neither may the page be much larger than the document.
        assert!(rendered.html.len() < 100 * text.len(), "{name}");
    }
}

/// Writing these characters once took time that grew with the square of their
/// number, which only shows in megabytes: this would take minutes.
#[test]
fn megabytes_of_references() {
    let start = Instant::now();
    for (name, text) in slow::documents(3_000_000) {
        if name.contains('&') || name.contains('©') || name.contains("spaces") {
            let rendered = render(text.as_bytes(), &RenderOptions::default());
            assert!(rendered.notices.is_empty(), "{name}");
            assert!(start.elapsed() < 5 * LIMIT, "{name}");
        }
    }
}

/// Webviews flatten pages nested deeper than 512 elements, and scripts that walk
/// them may run out of stack before that.
fn depth(html: &str) -> usize {
    let page = scraper::Html::parse_fragment(html);
    let (mut deepest, mut depth) = (0, 0);
    for edge in page.tree.root().traverse() {
        match edge {
            Edge::Open(_) => depth += 1,
            Edge::Close(_) => depth -= 1,
        }
        deepest = deepest.max(depth);
    }
    deepest
}

#[test]
fn large_documents_are_not_highlighted() {
    let code = "```rust\nfn main() {}\n```\n\n";
    let is_highlighted = |text: &str| {
        render(text.as_bytes(), &RenderOptions::default())
            .html
            .contains("hl-")
    };
    assert!(is_highlighted(code));
    assert!(!is_highlighted(
        &(code.to_owned() + &"a\n".repeat(1_000_000))
    ));
}

#[test]
fn odd_input() {
    for bytes in [
        &b""[..],
        b"\n",
        b"\0",
        b"\xFF",
        b"\xFF\xFE",
        b"\xFF\xFE\0",
        b"\r",
        b"<",
        b"&#",
    ] {
        let rendered = render(bytes, &RenderOptions::default());
        assert!(rendered.outline.is_empty(), "{bytes:?}");
        assert_eq!(rendered.title, None, "{bytes:?}");
    }
}
