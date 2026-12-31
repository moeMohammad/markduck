//! HTML written by the author of a document.
//!
//! Markdown cuts raw HTML into pieces: `<details>` may arrive in one block and
//! `</details>` in another, with paragraphs between them. Each piece is taken apart
//! here and only what is allowed is written again, from scratch. Because of that,
//! misreading a malformed tag can lose something but cannot let anything through.
//!
//! Open elements are tracked across pieces, so that every element ends inside the
//! Markdown block it started in and the result is always well nested. Without
//! this, a few thousand unclosed `<b>` would make an HTML parser repeat each of
//! them in every following paragraph.

use crate::entities;
use crate::escape::push_escaped;
use crate::images::Images;
use crate::outline::{Outline, ID_PREFIX};
use crate::target::{classify, strip_ignored, Target};

/// Tags that may appear in the output, from documents or from the renderer.
pub(crate) const ALLOWED_TAGS: [&str; 67] = [
    "a",
    "abbr",
    "b",
    "bdi",
    "bdo",
    "blockquote",
    "br",
    "caption",
    "center",
    "cite",
    "code",
    "col",
    "colgroup",
    "dd",
    "del",
    "details",
    "dfn",
    "div",
    "dl",
    "dt",
    "em",
    "figcaption",
    "figure",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "hr",
    "i",
    "img",
    "ins",
    "kbd",
    "li",
    "mark",
    "ol",
    "p",
    "picture",
    "pre",
    "q",
    "rp",
    "rt",
    "ruby",
    "s",
    "samp",
    "small",
    "source",
    "span",
    "strike",
    "strong",
    "sub",
    "summary",
    "sup",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "time",
    "tr",
    "tt",
    "u",
    "ul",
    "var",
    "wbr",
];

/// Page structure becomes plain blocks: to a screen reader, a second `<main>` or
/// `<nav>` would look like part of the app.
const AS_DIV: [&str; 11] = [
    "address", "article", "aside", "fieldset", "footer", "form", "header", "hgroup", "main", "nav",
    "section",
];

/// Removed together with what is inside, which is code and not text to read.
pub(crate) const DROPPED_WITH_CONTENT: [&str; 8] = [
    "iframe", "math", "noembed", "noframes", "script", "style", "svg", "template",
];

const VOID: [&str; 6] = ["br", "col", "hr", "img", "source", "wbr"];

/// A start tag of one of these ends an open `<p>`.
const BLOCKS: [&str; 24] = [
    "blockquote",
    "center",
    "dd",
    "details",
    "div",
    "dl",
    "dt",
    "figcaption",
    "figure",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "hr",
    "li",
    "ol",
    "p",
    "pre",
    "summary",
    "table",
    "ul",
    "tr",
];

/// HTML parsers reopen these in every following block if they are not closed.
const FORMATTING: [&str; 11] = [
    "a", "b", "code", "em", "i", "s", "small", "strike", "strong", "tt", "u",
];

/// Attributes copied as they are. The others that survive are handled one by one.
const PLAIN_ATTRIBUTES: &[(&str, &[&str])] = &[
    ("title", &TITLED),
    ("lang", &[]),
    ("dir", &[]),
    ("align", &[]),
    ("valign", &["td", "th", "tr"]),
    (
        "width",
        &[
            "img", "source", "table", "td", "th", "col", "colgroup", "hr",
        ],
    ),
    ("height", &["img", "source", "td", "th"]),
    ("sizes", &["img", "source"]),
    ("media", &["source"]),
    ("type", &["source", "ol", "ul"]),
    ("scope", &["th"]),
    ("open", &["details"]),
    ("start", &["ol"]),
    ("reversed", &["ol"]),
    ("value", &["li"]),
    ("datetime", &["time", "ins", "del"]),
];

/// Elements that may have a tooltip. On a link, or on anything around or inside
/// one, it could name another destination than the real one.
const TITLED: [&str; 2] = ["abbr", "img"];

/// The attributes by which one cell covers many, and the most a cell may cover.
pub(crate) const SPANS: [(&str, u32); 3] = [("colspan", 100), ("rowspan", 1000), ("span", 100)];

/// How many places in tables such cells may cover in one document. Web engines lay
/// out each of them: a few hundred cells of the largest size would take minutes.
const MAX_SPANNED: u32 = 10_000;

/// Web engines spend time on every column in every row, used or not.
const MAX_CELLS_IN_ROW: usize = 1000;

const MAX_OPEN: usize = 64;
const MAX_FORMATTING: usize = 8;

/// Attributes after this many are ignored; real tags have a handful.
const MAX_ATTRIBUTES: usize = 32;

struct Open {
    tag: &'static str,
    end: &'static str,
    /// Table cells begun directly inside.
    cells: usize,
}

/// The elements from raw HTML that are open at the current point of the document.
#[derive(Default)]
pub(crate) struct RawHtml {
    open: Vec<Open>,
    /// For every Markdown block or span around the current point: how many elements
    /// were open when it began. Those belong to the outside and stay open.
    scopes: Vec<usize>,
    /// Places in tables covered by cells larger than one.
    spanned: u32,
}

/// What a tag needs to be written, besides itself.
pub(crate) struct Surroundings<'s, 'a> {
    pub(crate) images: &'s mut Images<'a>,
    pub(crate) outline: &'s mut Outline,
    /// `data-sourcepos` for the first block element.
    pub(crate) sourcepos: Option<String>,
    /// Inside a link written in Markdown.
    pub(crate) in_link: bool,
}

impl RawHtml {
    pub(crate) fn enter_scope(&mut self) {
        self.scopes.push(self.open.len());
    }

    /// Closes what was opened in the scope and not closed.
    pub(crate) fn leave_scope(&mut self, images: &mut Images<'_>, out: &mut String) {
        let base = self.scopes.pop().unwrap_or(0);
        self.close_down_to(base, images, out);
    }

    pub(crate) fn in_link(&self) -> bool {
        self.open.iter().any(|open| open.tag == "a")
    }

    /// To be called before a Markdown block, which cannot be inside a `<p>`.
    pub(crate) fn end_paragraph(&mut self, images: &mut Images<'_>, out: &mut String) {
        if let Some(i) = self.find(|tag| tag == "p", is_table_part) {
            self.close_down_to(i, images, out);
        }
    }

    /// Writes one piece of raw HTML.
    pub(crate) fn write(&mut self, html: &str, mut to: Surroundings<'_, '_>, out: &mut String) {
        let tokens: Vec<_> = Tokens { rest: html }.collect();
        for (i, token) in tokens.iter().enumerate() {
            match token {
                // Character references stay: `&copy;` means the same in the output.
                Token::Text(text) => push_text(out, text),
                Token::Start(tag) => self.start(tag, &tokens[i + 1..], &mut to, out),
                Token::End(name) => self.end(name, to.images, out),
            }
        }
    }

    fn start(
        &mut self,
        tag: &Tag<'_>,
        following: &[Token<'_>],
        to: &mut Surroundings<'_, '_>,
        out: &mut String,
    ) {
        let Some(name) = allowed(&tag.name) else {
            return;
        };
        self.close_implied(name, to.images, out);
        let in_link = to.in_link || self.in_link();
        match name {
            "img" => return write_image(tag, in_link, to.images, out),
            "source" => return write_source(tag, to.images, out),
            _ => {}
        }
        if matches!(name, "td" | "th") {
            if let Some(row) = self.open.last_mut() {
                row.cells += 1;
                if row.cells > MAX_CELLS_IN_ROW {
                    return;
                }
            }
        }
        let is_void = VOID.contains(&name);
        let is_formatting = FORMATTING.contains(&name);
        let formatting = self.open.iter().filter(|o| FORMATTING.contains(&o.tag));
        if !is_void
            && (self.open.len() >= MAX_OPEN
                || (is_formatting && formatting.count() >= MAX_FORMATTING))
        {
            return;
        }

        // Tables scroll in a box of their own, like those written in Markdown.
        let is_outer_table = name == "table" && self.open.iter().all(|o| o.tag != "table");
        if is_outer_table {
            out.push_str("<div class=\"md-table\">");
        }
        out.push('<');
        out.push_str(name);
        write_attributes(name, tag, in_link, out);
        self.write_spans(name, tag, out);
        write_id(name, tag, following, to.outline, out);
        if BLOCKS.contains(&name) {
            if let Some(sourcepos) = to.sourcepos.take() {
                out.push_str(&format!(" data-sourcepos=\"{sourcepos}\""));
            }
        }
        out.push('>');

        if name == "picture" {
            to.images.enter_picture();
        }
        if !is_void {
            self.open.push(Open {
                tag: name,
                end: if is_outer_table { "</table></div>" } else { "" },
                cells: 0,
            });
        }
    }

    /// Writes how many cells one covers, until a document has had its share.
    fn write_spans(&mut self, name: &str, tag: &Tag<'_>, out: &mut String) {
        let allowed: &[&str] = match name {
            "td" | "th" => &["colspan", "rowspan"],
            "col" | "colgroup" => &["span"],
            _ => return,
        };
        let spans = allowed.iter().filter_map(|attribute| {
            let span = clamped_span(attribute, tag.get(attribute)?)?;
            (span > 1).then_some((attribute, span))
        });
        let area: u32 = spans.clone().map(|(_, span)| span).product();
        if area > 1 && self.spanned + area <= MAX_SPANNED {
            self.spanned += area;
            for (attribute, span) in spans {
                out.push_str(&format!(" {attribute}=\"{span}\""));
            }
        }
    }

    fn end(&mut self, name: &str, images: &mut Images<'_>, out: &mut String) {
        let Some(name) = allowed(name) else {
            return;
        };
        // `</div>` in a table cell does not end a `<div>` around the table.
        let boundary = |tag: &str| is_table_part(tag) && !is_table_part(name);
        if let Some(i) = self.find(|tag| tag == name, boundary) {
            self.close_down_to(i, images, out);
        }
    }

    /// End tags that HTML allows to leave out.
    fn close_implied(&mut self, name: &str, images: &mut Images<'_>, out: &mut String) {
        if BLOCKS.contains(&name) {
            self.end_paragraph(images, out);
        }
        let (same, within): (&[&str], &[&str]) = match name {
            "li" => (&["li"], &["ul", "ol", "table"]),
            "dt" | "dd" => (&["dt", "dd"], &["dl", "table"]),
            "td" | "th" => (&["td", "th"], &["table"]),
            "tr" => (&["tr"], &["table"]),
            "thead" | "tbody" | "tfoot" => (&["thead", "tbody", "tfoot"], &["table"]),
            "a" => (&["a"], &["table"]),
            _ => return,
        };
        if let Some(i) = self.find(|tag| same.contains(&tag), |tag| within.contains(&tag)) {
            self.close_down_to(i, images, out);
        }
    }

    /// Searches the current scope from the inside out, not past a `boundary`.
    fn find(
        &self,
        wanted: impl Fn(&str) -> bool,
        boundary: impl Fn(&str) -> bool,
    ) -> Option<usize> {
        let base = self.scopes.last().copied().unwrap_or(0);
        for i in (base..self.open.len()).rev() {
            if wanted(self.open[i].tag) {
                return Some(i);
            }
            if boundary(self.open[i].tag) {
                return None;
            }
        }
        None
    }

    fn close_down_to(&mut self, len: usize, images: &mut Images<'_>, out: &mut String) {
        for open in self.open.drain(len..).rev() {
            if open.end.is_empty() {
                out.push_str("</");
                out.push_str(open.tag);
                out.push('>');
            } else {
                out.push_str(open.end);
            }
            if open.tag == "picture" {
                images.leave_picture();
            }
        }
    }
}

fn is_table_part(tag: &str) -> bool {
    matches!(
        tag,
        "table" | "thead" | "tbody" | "tfoot" | "tr" | "td" | "th" | "caption"
    )
}

/// The tag to write for a name in the document, if any.
fn allowed(name: &str) -> Option<&'static str> {
    if AS_DIV.contains(&name) {
        return Some("div");
    }
    ALLOWED_TAGS.iter().find(|tag| **tag == name).copied()
}

/// The value of one of [`SPANS`], at most what it may be. `None` if it is no number.
pub(crate) fn clamped_span(attribute: &str, value: &str) -> Option<u32> {
    let (_, max) = SPANS.iter().find(|(name, _)| *name == attribute)?;
    let span: u32 = value.trim().parse().ok()?;
    Some(span.clamp(1, *max))
}

fn write_attributes(name: &str, tag: &Tag<'_>, in_link: bool, out: &mut String) {
    for (attribute, value) in &tag.attributes {
        if in_link && attribute == "title" {
            continue;
        }
        let plain = PLAIN_ATTRIBUTES
            .iter()
            .any(|(plain, tags)| plain == attribute && (tags.is_empty() || tags.contains(&name)));
        if plain {
            push_raw_attribute(out, attribute, value);
        }
    }
    if let (true, Some(href)) = (name == "a", tag.get("href")) {
        if let Some(href) = link_href(&entities::decode(href)) {
            out.push_str(" href=\"");
            push_escaped(out, &href);
            out.push('"');
        }
    }
}

/// Writes the element's own id, or for a heading without one, an id from its text.
fn write_id(
    name: &str,
    tag: &Tag<'_>,
    following: &[Token<'_>],
    outline: &mut Outline,
    out: &mut String,
) {
    let named = tag.get("name").filter(|_| name == "a");
    let own = tag.get("id").or(named).filter(|id| !id.trim().is_empty());
    if let Some(id) = own {
        push_raw_attribute(out, "id", &format!("{ID_PREFIX}{id}"));
    }
    let Some(level) = heading_level(name) else {
        return;
    };
    let (text, slug) = heading_text(following);
    match own {
        Some(id) if !text.is_empty() => {
            outline.add_with_id(level, text, format!("{ID_PREFIX}{}", entities::decode(id)));
        }
        Some(_) => {}
        None => {
            if let Some(id) = outline.add(level, &text, &slug) {
                out.push_str(" id=\"");
                push_escaped(out, &id);
                out.push('"');
            }
        }
    }
}

/// The text up to the end of a heading that has just begun, or if there is none,
/// the descriptions of its images; and what its id is made from. Stops at any other
/// heading, so the cost stays linear however many are left open.
fn heading_text(following: &[Token<'_>]) -> (String, String) {
    let (mut text, mut alt) = (String::new(), String::new());
    for token in following {
        match token {
            Token::Text(part) => text.push_str(&entities::decode(part)),
            Token::Start(Tag { name, .. }) | Token::End(name) if heading_level(name).is_some() => {
                break;
            }
            Token::Start(tag) if tag.name == "img" => {
                alt.push_str(&entities::decode(tag.get("alt").unwrap_or_default()));
            }
            _ => {}
        }
    }
    let chosen = if text.trim().is_empty() { &alt } else { &text };
    let shown = chosen.split_whitespace().collect::<Vec<_>>().join(" ");
    (shown, text)
}

fn heading_level(tag: &str) -> Option<u8> {
    match tag.as_bytes() {
        [b'h', level @ b'1'..=b'6'] => Some(level - b'0'),
        _ => None,
    }
}

fn write_image(tag: &Tag<'_>, in_link: bool, images: &mut Images<'_>, out: &mut String) {
    let mut attributes = String::new();
    write_attributes("img", tag, in_link, &mut attributes);
    if let Some(id) = tag.get("id") {
        push_raw_attribute(&mut attributes, "id", &format!("{ID_PREFIX}{id}"));
    }
    let decoded = |name| tag.get(name).map(entities::decode);
    let markup = images.markup(
        decoded("src").as_deref(),
        decoded("srcset").as_deref(),
        &attributes,
    );
    out.push_str(&markup.before);
    push_text(out, tag.get("alt").unwrap_or_default());
    out.push_str(&markup.after);
}

fn write_source(tag: &Tag<'_>, images: &mut Images<'_>, out: &mut String) {
    // Elsewhere it belongs to a video or audio element, which are removed.
    let Some(srcset) = tag.get("srcset").filter(|_| images.in_picture()) else {
        return;
    };
    if let Some(srcset) = images.shown_srcset(&entities::decode(srcset)) {
        out.push_str("<source srcset=\"");
        push_escaped(out, &srcset);
        out.push('"');
        write_attributes("source", tag, false, out);
        out.push('>');
    }
}

/// The address a link may have, or `None` if it would do nothing or worse.
pub(crate) fn link_href(href: &str) -> Option<String> {
    (!matches!(classify(href), Target::Unsupported(_))).then(|| strip_ignored(href))
}

/// Copies text or an attribute value whose character references are still encoded.
fn push_text(out: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
}

fn push_raw_attribute(out: &mut String, name: &str, value: &str) {
    out.push(' ');
    out.push_str(name);
    out.push_str("=\"");
    push_text(out, value);
    out.push('"');
}

struct Tag<'a> {
    name: String,
    attributes: Vec<(String, &'a str)>,
}

impl<'a> Tag<'a> {
    fn get(&self, name: &str) -> Option<&'a str> {
        let (_, value) = self.attributes.iter().find(|(n, _)| n == name)?;
        Some(value)
    }
}

enum Token<'a> {
    Text(&'a str),
    Start(Tag<'a>),
    End(String),
}

/// Splits HTML into text and tags. Comments, declarations, unfinished tags and
/// elements that are dropped with their content leave no token.
struct Tokens<'a> {
    rest: &'a str,
}

impl<'a> Iterator for Tokens<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Token<'a>> {
        loop {
            if self.rest.is_empty() {
                return None;
            }
            let start = self.rest.find('<').unwrap_or(self.rest.len());
            if start > 0 {
                return Some(Token::Text(self.take(start)));
            }
            let bytes = self.rest.as_bytes();
            let is_letter = |i: usize| bytes.get(i).is_some_and(u8::is_ascii_alphabetic);
            if is_letter(1) {
                self.take(1);
                let tag = self.tag()?;
                if DROPPED_WITH_CONTENT.contains(&tag.name.as_str()) {
                    self.skip_past_end_of(&tag.name);
                    continue;
                }
                return Some(Token::Start(tag));
            }
            match bytes.get(1) {
                Some(b'/') if is_letter(2) => {
                    self.take(2);
                    return Some(Token::End(self.tag()?.name));
                }
                Some(b'!') if self.rest.starts_with("<!--") => self.skip_past("-->"),
                Some(b'!' | b'?' | b'/') => self.skip_past(">"),
                _ => return Some(Token::Text(self.take(1))),
            }
        }
    }
}

impl<'a> Tokens<'a> {
    fn take(&mut self, len: usize) -> &'a str {
        let (taken, rest) = self.rest.split_at(len);
        self.rest = rest;
        taken
    }

    fn take_until(&mut self, stop: impl Fn(char) -> bool) -> &'a str {
        self.take(self.rest.find(stop).unwrap_or(self.rest.len()))
    }

    fn skip_past(&mut self, end: &str) {
        let len = self
            .rest
            .find(end)
            .map_or(self.rest.len(), |i| i + end.len());
        self.take(len);
    }

    fn skip_past_end_of(&mut self, name: &str) {
        while !self.rest.is_empty() {
            self.skip_past("</");
            let found = self.rest.get(..name.len());
            if found.is_some_and(|found| found.eq_ignore_ascii_case(name)) {
                self.skip_past(">");
                return;
            }
        }
    }

    /// Reads a tag from its name to its `>`. `None` if it has no end.
    fn tag(&mut self) -> Option<Tag<'a>> {
        let is_space = |c: char| c.is_ascii_whitespace();
        let name = self.take_until(|c| is_space(c) || matches!(c, '/' | '>'));
        let mut tag = Tag {
            name: name.to_ascii_lowercase(),
            attributes: Vec::new(),
        };
        loop {
            self.take_until(|c| !is_space(c) && c != '/');
            match self.rest.chars().next()? {
                '>' => {
                    self.take(1);
                    return Some(tag);
                }
                first => {
                    // The name may start with `=`, and with nothing else that ends it.
                    let len = first.len_utf8();
                    let tail = &self.rest[len..];
                    let end = tail
                        .find(|c| is_space(c) || matches!(c, '/' | '>' | '='))
                        .unwrap_or(tail.len());
                    let name = self.take(len + end).to_ascii_lowercase();
                    let value = self.attribute_value()?;
                    if tag.attributes.len() < MAX_ATTRIBUTES && tag.get(&name).is_none() {
                        tag.attributes.push((name, value));
                    }
                }
            }
        }
    }

    fn attribute_value(&mut self) -> Option<&'a str> {
        let is_space = |c: char| c.is_ascii_whitespace();
        self.take_until(|c| !is_space(c));
        if !self.rest.starts_with('=') {
            return Some("");
        }
        self.take(1);
        self.take_until(|c| !is_space(c));
        match self.rest.chars().next()? {
            quote @ ('"' | '\'') => {
                self.take(1);
                let value = self.take(self.rest.find(quote)?);
                self.take(1);
                Some(value)
            }
            _ => Some(self.take_until(|c| is_space(c) || c == '>')),
        }
    }
}
