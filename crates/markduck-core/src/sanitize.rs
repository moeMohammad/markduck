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
use crate::raw_html::{clamped_span, ALLOWED_TAGS, DROPPED_WITH_CONTENT, SPANS};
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

/// For each `&` and each non-breaking space (or other character that begins with the
/// same byte), html5ever searches the rest of the text or attribute when it writes
/// it. Megabytes of them in one piece would take minutes. So texts are cut into
/// pieces of about this size, and attributes that cost more than [`MAX_SEARCHED`]
/// are dropped.
const TEXT_PIECE: usize = 4096;

/// Bytes to search for one attribute; takes a few milliseconds.
const MAX_SEARCHED: usize = 1 << 28;

/// Not an allowed element, so it is gone from the result, but the texts on its two
/// sides stay apart. A comment would not do that for text directly in a table.
const CUT: &str = "<x></x>";

pub(crate) fn sanitize(html: String, allow_remote_images: bool) -> String {
    static BLOCKING: LazyLock<Builder<'static>> = LazyLock::new(|| builder(false));
    static ALLOWING: LazyLock<Builder<'static>> = LazyLock::new(|| builder(true));
    let builder = if allow_remote_images {
        &ALLOWING
    } else {
        &BLOCKING
    };
    let pieces = cut_texts(&html);
    drop(html);
    let clean = builder.clean(&pieces);
    let mut out = Vec::with_capacity(pieces.len());
    drop(pieces);
    clean.write_to(&mut out).expect("a Vec takes any bytes");
    String::from_utf8(out).expect("made from strings")
}

/// Relies on `>` being escaped in attributes. If one is not, a cut may land in the
/// middle of a tag, and what comes of that is still sanitized.
fn cut_texts(html: &str) -> String {
    let mut out = String::with_capacity(html.len() + html.len() / TEXT_PIECE * CUT.len());
    let mut in_tag = false;
    let mut last = 0;
    for (i, byte) in html.bytes().enumerate() {
        match byte {
            b'<' => in_tag = true,
            b'>' => in_tag = false,
            // Neither is ever inside a character or a character reference.
            b'&' | 0xC2 if !in_tag && i - last >= TEXT_PIECE => {
                out.push_str(&html[last..i]);
                out.push_str(CUT);
                last = i;
            }
            _ => {}
        }
    }
    out.push_str(&html[last..]);
    out
}

fn is_slow_to_write(value: &str) -> bool {
    value.len() > TEXT_PIECE && {
        let searches = value.bytes().filter(|b| matches!(b, b'&' | 0xC2)).count();
        searches.saturating_mul(value.len()) > MAX_SEARCHED
    }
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
        .clean_content_tags(set(&DROPPED_WITH_CONTENT))
        .generic_attributes(set(&[
            "align",
            "class",
            "data-sourcepos",
            "dir",
            "id",
            "lang",
        ]))
        .tag_attributes(HashMap::from([
            ("a", set(&["aria-label", "href"])),
            ("abbr", set(&["title"])),
            ("col", set(&["span", "width"])),
            ("colgroup", set(&["span", "width"])),
            ("del", set(&["datetime"])),
            ("details", set(&["open"])),
            ("div", set(&["data-lang"])),
            ("hr", set(&["width"])),
            (
                "img",
                set(&["alt", "height", "sizes", "src", "srcset", "title", "width"]),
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
    if is_slow_to_write(value) {
        return None;
    }
    if SPANS.iter().any(|(span, _)| *span == name) {
        return Some(clamped_span(name, value)?.to_string().into());
    }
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
            ("<p title=x>a</p><a title=x>b</a>", "<p>a</p><a>b</a>"),
            (
                "<table><tbody><tr><td colspan=x rowspan=65534>a</td></tr></tbody></table>",
                "<table><tbody><tr><td rowspan=\"1000\">a</td></tr></tbody></table>",
            ),
            ("<p id=app class=toolbar>a</p>", "<p>a</p>"),
            ("<p id=md-a class='md-code x'>a</p>", "<p id=\"md-a\">a</p>"),
            (
                "<input type=text value=x name=y>",
                "<input type=\"checkbox\" disabled=\"\">",
            ),
            ("<form action=x><button>a</button></form>", "a"),
            (
                "<iframe src=x>a</iframe><object data=x>b</object><embed src=x>",
                "b",
            ),
            (
                "<svg><a xlink:href=javascript:x>a</a></svg><math>b</math>",
                "",
            ),
            ("<!-- a --><base href=x><link href=x><meta charset=x>", ""),
        ] {
            let actual = sanitize(html.to_owned(), false);
            let sorted = |html: &str| {
                let mut parts: Vec<_> = html.split([' ', '>']).map(str::to_owned).collect();
                parts.sort();
                parts
            };
            assert_eq!(sorted(&actual), sorted(clean), "{html} → {actual}");
        }
        assert_eq!(
            sanitize("<img src=https://x/y><img src=//x/y>".to_owned(), true),
            "<img src=\"https://x/y\"><img>"
        );
    }

    #[test]
    fn long_texts_stay_whole() {
        for text in ["&amp;", "a&nbsp;\u{a0}©", "&lt;b&gt; ", "ab\n"] {
            let text = text.repeat(5000);
            let html = format!("<pre>a{text}</pre>{text}<b>{text}</b>");
            let expected = html.replace('\u{a0}', "&nbsp;");
            assert_eq!(sanitize(html, false), expected);
        }
        // Text cannot be directly in a table. HTML parsers put it before.
        let text = "a&amp;".repeat(5000);
        assert_eq!(
            sanitize(format!("<table>{text}<tbody>{text}</tbody></table>"), false),
            format!("{text}{text}<table><tbody></tbody></table>")
        );
    }

    #[test]
    fn attributes_that_take_long_to_write_are_dropped() {
        let image = |url: &str| sanitize(format!("<img src=\"{url}\">"), false);
        let data = |rest: &str| format!("data:image/svg+xml,{rest}");
        assert_eq!(image(&data(&"&amp;".repeat(100_000))), "<img>");
        let picture = data(&("&amp;".repeat(10) + &"a".repeat(1_000_000)));
        assert_eq!(image(&picture), format!("<img src=\"{picture}\">"));
    }
}
