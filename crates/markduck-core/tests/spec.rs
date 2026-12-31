//! The examples of the CommonMark and GitHub specifications.
//!
//! MarkDuck adds wrappers, ids and highlighting, removes unsafe HTML and has more
//! syntax, so pages are compared by what they show: elements and text, without
//! attributes other than addresses.

mod common;

use markduck_core::{render, RenderOptions};
use scraper::{ElementRef, Html, Node};

struct Example {
    number: usize,
    section: String,
    extension: String,
    markdown: String,
    html: String,
}

fn examples(file: &str) -> Vec<Example> {
    let fence = "`".repeat(32);
    let text = std::fs::read_to_string(common::fixtures().join("spec").join(file)).unwrap();
    let text = text.replace("\r\n", "\n");
    let mut lines = text.lines();
    let mut section = String::new();
    let mut examples = Vec::new();
    while let Some(line) = lines.next() {
        if let Some(info) = line.strip_prefix(&format!("{fence} example")) {
            let mut part = |end: &str| {
                let lines = lines.by_ref().take_while(|line| *line != end);
                lines.map(|line| line.replace('→', "\t") + "\n").collect()
            };
            examples.push(Example {
                number: examples.len() + 1,
                section: section.clone(),
                extension: info.trim().to_owned(),
                markdown: part("."),
                html: part(&fence),
            });
        } else if line.starts_with('#') {
            section = line.trim_start_matches(['#', ' ']).to_owned();
        }
    }
    examples
}

/// Elements and text, with whitespace between blocks left out.
fn outline(html: &str) -> String {
    fn walk(element: ElementRef<'_>, in_pre: bool, out: &mut String) {
        for child in element.children() {
            match child.value() {
                Node::Text(text) if in_pre => out.push_str(text),
                Node::Text(text) => {
                    let mut words = text.split_whitespace().peekable();
                    if text.starts_with(char::is_whitespace) || words.peek().is_none() {
                        out.push(' ');
                    }
                    out.push_str(&words.collect::<Vec<_>>().join(" "));
                    if text.ends_with(char::is_whitespace) {
                        out.push(' ');
                    }
                }
                Node::Element(element) => {
                    let child = ElementRef::wrap(child).unwrap();
                    let name = element.name();
                    // Our wrappers and highlighting.
                    let is_ours = element.attr("class").is_some_and(|class| {
                        class.starts_with("hl-") || class == "md-code" || class == "md-table"
                    });
                    if is_ours {
                        walk(child, in_pre, out);
                        continue;
                    }
                    out.push('<');
                    out.push_str(name);
                    // Ours always has one, to be read out as "no description".
                    let alt = element.attr("alt").filter(|alt| !alt.is_empty());
                    if let Some(alt) = alt {
                        out.push_str(&format!(" alt={alt}"));
                    }
                    for address in ["href", "src", "title", "start", "align"] {
                        // Links lose their title: it could lie about the address.
                        if name == "a" && address == "title" {
                            continue;
                        }
                        if let Some(value) = element.attr(address) {
                            out.push_str(&format!(" {address}={}", decoded(value)));
                        }
                    }
                    out.push('>');
                    walk(child, in_pre || name == "pre", out);
                    out.push_str(&format!("</{name}>"));
                }
                _ => {}
            }
        }
    }
    let mut out = String::new();
    walk(Html::parse_fragment(html).root_element(), false, &mut out);
    let mut out = out
        .split(' ')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    // Whitespace only matters between inline elements.
    const BLOCKS: &str = "p h1 h2 h3 li ul ol blockquote pre hr table thead tbody tr th td div";
    for tag in BLOCKS.split(' ') {
        for tag in [format!("<{tag}>"), format!("</{tag}>")] {
            out = out.replace(&format!(" {tag}"), &tag);
            out = out.replace(&format!("{tag} "), &tag);
        }
    }
    out
}

/// The specifications percent-encode addresses. We keep them as written, and the
/// encoding does not change where they lead.
fn decoded(address: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = address.as_bytes();
    while let Some((&byte, tail)) = rest.split_first() {
        let hex = (byte == b'%')
            .then(|| std::str::from_utf8(tail.get(..2)?).ok())
            .flatten();
        match hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
            Some(decoded) => {
                bytes.push(decoded);
                rest = &tail[2..];
            }
            None => {
                bytes.push(byte);
                rest = tail;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn differing(examples: &[Example]) -> Vec<usize> {
    // Images keep their address, so that it can be compared.
    let resolve = |path: &str| Some(path.to_owned());
    let options = RenderOptions {
        allow_remote_images: true,
        resolve_image: Some(&resolve),
    };
    let mut differing = Vec::new();
    for example in examples {
        let actual = outline(&render(example.markdown.as_bytes(), &options).html);
        let expected = outline(&example.html);
        if actual != expected {
            println!(
                "{} ({})\n{}\nexpected {expected}\nactual   {actual}\n",
                example.number, example.section, example.markdown
            );
            differing.push(example.number);
        }
    }
    differing
}

/// Unknown tags are removed.
const UNKNOWN_TAGS: [usize; 4] = [201, 491, 524, 536];
/// A tag that is never closed ends with its paragraph instead of the document.
const UNCLOSED_TAGS: [usize; 6] = [344, 476, 477, 494, 642, 643];
/// Links that would do nothing are not links.
const SCHEMES: [usize; 4] = [596, 598, 599, 601];
/// GitHub's syntax makes these links; CommonMark says they are none.
const BARE_ADDRESSES: [usize; 4] = [602, 608, 611, 612];

#[test]
fn commonmark() {
    let all = examples("commonmark.txt");
    assert_eq!(all.len(), 652);
    // The point of these is that raw HTML passes unchanged. Ours is that it does not.
    let examples: Vec<_> = all
        .into_iter()
        .filter(|e| !matches!(e.section.as_str(), "HTML blocks" | "Raw HTML"))
        .collect();
    let mut known = [&UNKNOWN_TAGS[..], &UNCLOSED_TAGS, &SCHEMES, &BARE_ADDRESSES].concat();
    known.sort_unstable();
    assert_eq!(differing(&examples), known);
}

#[test]
fn github() {
    let examples: Vec<_> = examples("gfm.txt")
        .into_iter()
        .filter(|e| !matches!(e.extension.as_str(), "" | "disabled"))
        .collect();
    assert_eq!(examples.len(), 22);
    // One has an `ftp:` link, the other expects forbidden tags to be shown as text.
    assert_eq!(differing(&examples), [628, 652]);
}
