//! The last step: an allowlist over the finished HTML.
//!
//! The renderer already produces nothing that this would have to remove. It is
//! here so that a mistake there is a missing picture and not a security hole.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use ammonia::Builder;

use crate::highlight;
use crate::images::{is_data_image, parse_srcset};
use crate::outline::ID_PREFIX;
use crate::raw_html::ALLOWED_TAGS;
use crate::target::{classify, Target};

/// Every class MarkDuck generates, besides the `hl-` ones.
const CLASSES: [&str; 19] = [
    "md-alert",
    "md-alert-caution",
    "md-alert-important",
    "md-alert-note",
    "md-alert-tip",
    "md-alert-title",
    "md-alert-warning",
    "md-code",
    "md-footnote-back",
    "md-footnote-ref",
    "md-footnotes",
    "md-frontmatter",
    "md-math",
    "md-math-display",
    "md-mermaid",
    "md-mermaid-blocked",
    "md-remote-image",
    "md-table",
    "md-task",
];

/// Tags MarkDuck writes itself but does not accept from a document's own HTML.
const OWN_TAGS: [&str; 2] = ["input", "section"];

/// Where the app serves local images; see docs/ipc.md.
const LOCAL_IMAGES: [&str; 2] = ["mdimg://localhost/", "http://mdimg.localhost/"];

pub(crate) fn sanitize(html: &str, allow_remote_images: bool) -> String {
    static BLOCKING: LazyLock<Builder<'static>> = LazyLock::new(|| builder(false));
    static ALLOWING: LazyLock<Builder<'static>> = LazyLock::new(|| builder(true));
    let builder = if allow_remote_images {
        &ALLOWING
    } else {
        &BLOCKING
    };
    builder.clean(html).to_string()
}

fn builder(allow_remote_images: bool) -> Builder<'static> {
    let set = |names: &[&'static str]| names.iter().copied().collect::<HashSet<_>>();
    // `C:\notes.md` is a fine link, and to a URL parser `c` is its scheme.
    const LETTERS: &str = "abcdefghijklmnopqrstuvwxyz";
    let schemes = ["http", "https", "mailto", "file", "data", "mdimg"]
        .into_iter()
        .chain((0..LETTERS.len()).map(|i| &LETTERS[i..=i]));

    let mut builder = Builder::empty();
    builder
        .tags(ALLOWED_TAGS.iter().chain(&OWN_TAGS).copied().collect())
        .clean_content_tags(set(&[
            "script", "style", "iframe", "noembed", "noframes", "textarea", "title", "xmp", "svg",
            "math", "template", "object",
        ]))
        .generic_attributes(set(&[
            "align",
            "class",
            "data-sourcepos",
            "dir",
            "id",
            "lang",
            "title",
        ]))
        .tag_attributes(HashMap::from([
            ("a", set(&["aria-label", "href"])),
            ("col", set(&["span", "width"])),
            ("colgroup", set(&["span", "width"])),
            ("del", set(&["datetime"])),
            ("details", set(&["open"])),
            ("div", set(&["data-lang"])),
            ("hr", set(&["width"])),
            (
                "img",
                set(&["alt", "height", "sizes", "src", "srcset", "width"]),
            ),
            ("input", set(&["checked", "disabled", "type"])),
            ("ins", set(&["datetime"])),
            ("li", set(&["value"])),
            ("ol", set(&["reversed", "start", "type"])),
            (
                "source",
                set(&["height", "media", "sizes", "srcset", "type", "width"]),
            ),
            ("span", set(&["data-src"])),
            ("table", set(&["width"])),
            (
                "td",
                set(&["colspan", "height", "rowspan", "valign", "width"]),
            ),
            (
                "th",
                set(&["colspan", "height", "rowspan", "scope", "valign", "width"]),
            ),
            ("time", set(&["datetime"])),
            ("tr", set(&["valign"])),
            ("ul", set(&["type"])),
        ]))
        // Whatever an `<input>` was, it leaves as a checkbox nobody can click.
        .set_tag_attribute_values(HashMap::from([(
            "input",
            HashMap::from([("type", "checkbox"), ("disabled", "")]),
        )]))
        .url_schemes(schemes.collect())
        .link_rel(None);
    if allow_remote_images {
        builder.attribute_filter(|tag, name, value| filter(tag, name, value, true));
    } else {
        builder.attribute_filter(|tag, name, value| filter(tag, name, value, false));
    }
    builder
}

fn filter<'v>(tag: &str, name: &str, value: &'v str, allow_remote: bool) -> Option<Cow<'v, str>> {
    let keep = match name {
        "class" => value.split(' ').all(is_known_class),
        "id" => value.starts_with(ID_PREFIX),
        "href" => !matches!(classify(value), Target::Unsupported(_)),
        "src" => may_load(value, allow_remote),
        "srcset" => parse_srcset(value)
            .iter()
            .all(|(url, _)| may_load(url, allow_remote)),
        // These repeat on every cell and would only make the page larger.
        "data-sourcepos" => {
            !matches!(tag, "td" | "th")
                && value
                    .bytes()
                    .all(|b| b.is_ascii_digit() || matches!(b, b':' | b'-'))
        }
        _ => true,
    };
    keep.then_some(Cow::Borrowed(value))
}

fn is_known_class(class: &str) -> bool {
    CLASSES.contains(&class) || highlight::CLASSES.contains(&class)
}

fn may_load(url: &str, allow_remote: bool) -> bool {
    if LOCAL_IMAGES.iter().any(|prefix| url.starts_with(prefix)) || is_data_image(url) {
        return true;
    }
    match classify(url) {
        Target::External(_) => allow_remote,
        Target::Local { .. } => true,
        Target::Fragment(_) | Target::Network(_) | Target::Unsupported(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::sanitize;

    /// The renderer never lets these through, so only this tests the safety net.
    #[test]
    fn stands_on_its_own() {
        for (html, clean) in [
            ("<script>x</script><style>x</style>a", "a"),
            ("<p onclick=x style=x>a</p>", "<p>a</p>"),
            ("<a href=javascript:x>a</a>", "<a>a</a>"),
            ("<a href=\"java\nscript:x\">a</a>", "<a>a</a>"),
            ("<a href=data:text/html,x target=_top>a</a>", "<a>a</a>"),
            ("<a href='C:\\a.md'>a</a>", "<a href=\"C:\\a.md\">a</a>"),
            ("<img src=https://x/y>", "<img>"),
            ("<img src=//x/y>", "<img>"),
            ("<img srcset='a.png 1x, https://x/y 2x'>", "<img>"),
            ("<img src=http://mdimg.localhost.x/y>", "<img>"),
            (
                "<img src=http://mdimg.localhost/1/y>",
                "<img src=\"http://mdimg.localhost/1/y\">",
            ),
            ("<p id=app class=toolbar>a</p>", "<p>a</p>"),
            ("<p id=md-a class='md-code x'>a</p>", "<p id=\"md-a\">a</p>"),
            (
                "<input type=text value=x name=y>",
                "<input type=\"checkbox\" disabled=\"\">",
            ),
            ("<form action=x><button>a</button></form>", "a"),
            (
                "<iframe src=x></iframe><object data=x>a</object><embed src=x>",
                "",
            ),
            (
                "<svg><a xlink:href=javascript:x>a</a></svg><math>b</math>",
                "",
            ),
            ("<!-- a --><base href=x><link href=x><meta charset=x>", ""),
        ] {
            let actual = sanitize(html, false);
            let sorted = |html: &str| {
                let mut parts: Vec<_> = html.split([' ', '>']).map(str::to_owned).collect();
                parts.sort();
                parts
            };
            assert_eq!(sorted(&actual), sorted(clean), "{html} → {actual}");
        }
        assert_eq!(
            sanitize("<img src=https://x/y><img src=//x/y>", true),
            "<img src=\"https://x/y\"><img>"
        );
    }
}
