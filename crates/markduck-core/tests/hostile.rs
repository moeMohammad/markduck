//! Whatever a document contains, the page it becomes must not run code, contact a
//! server or imitate the app. Checked on the parsed page, as a browser sees it.

mod common;

use std::collections::BTreeSet;

use markduck_core::{classify, Rendered, Target};
use scraper::{Html, Node};

const TAGS: &str = "a abbr b bdi bdo blockquote br caption center cite code col colgroup dd del \
    details dfn div dl dt em figcaption figure h1 h2 h3 h4 h5 h6 hr i img input ins kbd li mark ol \
    p picture pre q rp rt ruby s samp section small source span strike strong sub summary sup \
    table tbody td tfoot th thead time tr tt u ul var wbr";

const ATTRIBUTES: &str = "align alt aria-label checked class colspan data-lang data-sourcepos \
    data-src datetime dir disabled height href id lang media open reversed rowspan scope sizes \
    span src srcset start title type valign value width";

const CLASSES: &str = "md-alert md-alert-caution md-alert-important md-alert-note md-alert-tip \
    md-alert-title md-alert-warning md-code md-footnote-back md-footnote-ref md-footnotes \
    md-frontmatter md-math md-math-display md-mermaid md-mermaid-blocked md-remote-image \
    md-table md-task hl-comment hl-keyword hl-operator hl-string hl-number hl-constant \
    hl-function hl-type hl-variable hl-attribute hl-tag hl-heading hl-inserted hl-deleted";

fn check(name: &str, bytes: &[u8], allow_remote: bool) -> Rendered {
    let rendered = common::rendered(bytes, allow_remote);
    let list = |names: &'static str| names.split_whitespace().collect::<BTreeSet<_>>();
    let (tags, attributes, classes) = (list(TAGS), list(ATTRIBUTES), list(CLASSES));

    let page = Html::parse_fragment(&rendered.html);
    for node in page.tree.nodes() {
        let element = match node.value() {
            Node::Element(element) => element,
            Node::Text(_) | Node::Fragment | Node::Document => continue,
            other => panic!("{name}: unexpected {other:?}"),
        };
        let tag = element.name();
        if matches!(tag, "html" | "body") {
            continue; // Added by the parser around the fragment.
        }
        assert!(tags.contains(tag), "{name}: <{tag}>");
        for (attribute, value) in element.attrs() {
            let context = format!("{name}: <{tag} {attribute}=\"{value}\">");
            assert!(attributes.contains(attribute), "{context}");
            match attribute {
                "id" => assert!(value.starts_with("md-"), "{context}"),
                "class" => {
                    assert!(value.split(' ').all(|c| classes.contains(c)), "{context}");
                }
                "href" => {
                    assert_eq!(tag, "a", "{context}");
                    assert!(
                        !matches!(classify(value), Target::Unsupported(_)),
                        "{context}"
                    );
                }
                "src" => {
                    assert_eq!(tag, "img", "{context}");
                    assert!(is_safe_image(value, allow_remote), "{context}");
                }
                "srcset" => {
                    for candidate in value.split(',') {
                        let url = candidate.split_whitespace().next().unwrap_or_default();
                        assert!(is_safe_image(url, allow_remote), "{context}");
                    }
                }
                _ => {}
            }
        }
        if tag == "input" {
            assert_eq!(element.attr("type"), Some("checkbox"), "{name}");
            assert!(element.attr("disabled").is_some(), "{name}");
        }
    }

    // Links in the outline must lead somewhere.
    let ids: BTreeSet<_> = page
        .tree
        .nodes()
        .filter_map(|node| node.value().as_element()?.attr("id"))
        .collect();
    for heading in &rendered.outline {
        assert!(ids.contains(heading.id.as_str()), "{name}: {heading:?}");
    }
    rendered
}

fn is_safe_image(url: &str, allow_remote: bool) -> bool {
    url.starts_with("mdimg://localhost/1/")
        || url.starts_with("data:image/")
        || (allow_remote && (url.starts_with("https://") || url.starts_with("http://")))
}

#[test]
fn hostile_documents() {
    for (name, bytes) in common::documents("hostile") {
        check(&name, &bytes, false);
        let allowed = check(&name, &bytes, true);
        assert_eq!(allowed.remote_images, 0, "{name}");
    }
}

#[test]
fn ordinary_documents() {
    for (name, bytes) in common::documents("") {
        check(&name, &bytes, false);
        check(&name, &bytes, true);
    }
}

#[test]
fn everything_remote_is_counted() {
    let count = |name: &str| {
        let bytes = std::fs::read(common::fixtures().join("hostile").join(name)).unwrap();
        check(name, &bytes, false).remote_images
    };
    // 14 + 10 images, 2 pictures, and 5 nested ones.
    assert_eq!(count("remote-images.md"), 31);
    assert_eq!(count("network-paths.md"), 22);
    assert_eq!(count("mermaid.md"), 8);
}

#[test]
fn nothing_can_pass_for_the_app() {
    let bytes = std::fs::read(common::fixtures().join("hostile/forged-ui.md")).unwrap();
    let page = Html::parse_fragment(&check("forged-ui", &bytes, false).html);
    let classes: Vec<_> = page
        .tree
        .nodes()
        .filter_map(|node| node.value().as_element()?.attr("class"))
        .collect();
    // Only those of the document's own footnote.
    assert_eq!(
        classes,
        ["md-footnote-ref", "md-footnotes", "md-footnote-back"]
    );
}

/// Cuts the hostile documents to pieces and puts them together at random, which
/// finds combinations nobody thinks of.
#[test]
fn shuffled_documents() {
    let documents = common::documents("hostile");
    let pieces: Vec<&str> = documents
        .iter()
        .flat_map(|(_, bytes)| {
            let text = std::str::from_utf8(bytes).unwrap();
            text.split_inclusive(['\n', '>', '"', '`'])
        })
        .collect();
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut random = |limit: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % limit as u64) as usize
    };
    for round in 0..400 {
        let mut text = String::new();
        for _ in 0..random(60) {
            text.push_str(pieces[random(pieces.len())]);
            match random(6) {
                0 => text.push('\n'),
                1 => text.push_str("\n\n"),
                _ => {}
            }
        }
        check(
            &format!("round {round}:\n{text}\n"),
            text.as_bytes(),
            round % 2 == 0,
        );
    }
}
