//! Syntax tree → the HTML described in docs/ipc.md, not sanitized yet.

use std::collections::HashMap;
use std::fmt::{self, Write};

use comrak::html::{
    format_document_with_formatter, format_node_default, render_sourcepos, ChildRendering, Context,
};
use comrak::nodes::{
    AlertType, Node, NodeAlert, NodeCodeBlock, NodeFootnoteDefinition, NodeFootnoteReference,
    NodeLink, NodeTaskItem, NodeValue,
};
use comrak::options::Plugins;

use crate::escape::escaped;
use crate::images::Images;
use crate::mermaid;
use crate::outline::{heading_text, Outline};
use crate::raw_html::{link_href, RawHtml, Surroundings};
use crate::{highlight, parse};

/// Deeper nesting is shown without further indentation or styling. Webviews stop
/// nesting at 512 elements, and get slow well before that.
const MAX_DEPTH: usize = 100;

/// References to one footnote that can be jumped back to.
const MAX_BACK_LINKS: u32 = 100;

pub(crate) struct Output<'a> {
    pub(crate) images: Images<'a>,
    pub(crate) outline: Outline,
    pub(crate) has_math: bool,
    pub(crate) has_mermaid: bool,
}

struct State<'a> {
    output: Output<'a>,
    raw: RawHtml,
    /// Highlighted code, by the address of its node.
    code: HashMap<*const (), String>,
    /// For each container around the current node: whether its tags were written.
    containers: Vec<bool>,
    depth: usize,
    /// What to write after the description of each image being written.
    image_ends: Vec<String>,
    footnotes: u32,
    /// Links around the current node.
    links: usize,
}

type Ctx<'o, 'c, 'a> = Context<'o, 'c, State<'a>>;
type Rendering = Result<ChildRendering, fmt::Error>;

/// Writes the document into `html`.
pub(crate) fn write<'a>(
    root: Node<'_>,
    images: Images<'a>,
    highlight: bool,
    html: &mut String,
) -> Result<Output<'a>, fmt::Error> {
    let state = State {
        output: Output {
            images,
            outline: Outline::default(),
            has_math: false,
            has_mermaid: false,
        },
        raw: RawHtml::default(),
        code: if highlight {
            highlight_blocks(root)
        } else {
            HashMap::new()
        },
        containers: Vec::new(),
        depth: 0,
        image_ends: Vec::new(),
        footnotes: 0,
        links: 0,
    };
    let plugins = Plugins::default();
    let options = parse::options();
    let state = format_document_with_formatter(root, &options, html, &plugins, node, state)?;
    Ok(state.output)
}

fn highlight_blocks(root: Node<'_>) -> HashMap<*const (), String> {
    let nodes: Vec<_> = root
        .descendants()
        .filter(|node| {
            matches!(&node.data().value, NodeValue::CodeBlock(code) if !language(&code.info).is_empty())
        })
        .collect();
    let data: Vec<_> = nodes.iter().map(|node| node.data()).collect();
    let mut blocks = Vec::with_capacity(nodes.len());
    let mut keys = Vec::with_capacity(nodes.len());
    for (node, data) in nodes.iter().zip(&data) {
        if let NodeValue::CodeBlock(code) = &data.value {
            let lang = language(&code.info);
            if !matches!(lang, "math" | "mermaid") {
                blocks.push((lang, code.literal.as_str()));
                keys.push(address(node));
            }
        }
    }
    keys.into_iter()
        .zip(highlight::highlight_all(&blocks))
        .filter_map(|(key, html)| Some((key, html?)))
        .collect()
}

fn address(node: Node<'_>) -> *const () {
    std::ptr::from_ref(node).cast()
}

/// The language from the text after ```` ``` ````: `rust` from `rust,ignore`,
/// `js` from `js {1,3}`, `python` from `{.python}`.
fn language(info: &str) -> &str {
    let info = info.trim_start_matches(['{', '.', ' ']);
    let is_part = |c: char| c.is_alphanumeric() || matches!(c, '+' | '#' | '-' | '_' | '.');
    &info[..info.find(|c| !is_part(c)).unwrap_or(info.len())]
}

fn node(context: &mut Ctx<'_, '_, '_>, node: Node<'_>, entering: bool) -> Rendering {
    let data = node.data();
    let value = &data.value;
    let is_container = is_container(value);

    if entering {
        if value.block() && !matches!(value, NodeValue::HtmlBlock(_)) {
            write_raw(context, |raw, images, out| raw.end_paragraph(images, out))?;
        }
        if is_container && !context.user.enter(value) {
            return Ok(ChildRendering::HTML);
        }
    } else if is_container {
        write_raw(context, |raw, images, out| raw.leave_scope(images, out))?;
        if !context.user.leave(value) {
            return Ok(ChildRendering::HTML);
        }
    }

    match value {
        NodeValue::Document => {
            if !entering && context.user.footnotes > 0 {
                context.write_str("</ol>\n</section>\n")?;
            }
        }
        NodeValue::Emph(_) => tag(context, "em", entering)?,
        NodeValue::Strong(_) => tag(context, "strong", entering)?,
        NodeValue::Strikethrough(_) => tag(context, "del", entering)?,
        NodeValue::LineBreak if entering => context.write_str("<br>\n")?,
        NodeValue::Code(code) if entering => {
            context.write_str("<code>")?;
            context.escape(&code.literal)?;
            context.write_str("</code>")?;
        }
        NodeValue::Link(link) => write_link(context, link, entering)?,
        NodeValue::Image(link) => return write_image(context, link, entering),
        NodeValue::HtmlInline(html) if entering => {
            write_html(context, html, None)?;
        }
        NodeValue::HtmlBlock(html) if entering => {
            context.cr()?;
            write_html(context, &html.literal, Some(data.sourcepos.to_string()))?;
            context.cr()?;
        }
        NodeValue::Heading(heading) => {
            if entering {
                let (text, slug) = heading_text(node);
                let id = context.user.output.outline.add(heading.level, &text, &slug);
                context.cr()?;
                write!(context, "<h{}", heading.level)?;
                if let Some(id) = id {
                    write!(context, " id=\"{}\"", escaped(&id))?;
                }
                render_sourcepos(context, node)?;
                context.write_str(">")?;
            } else {
                writeln!(context, "</h{}>", heading.level)?;
            }
        }
        NodeValue::CodeBlock(code) if entering => write_code_block(context, node, code)?,
        NodeValue::Math(math) if entering => {
            context.user.output.has_math = true;
            // In the middle of a paragraph, where a `<div>` cannot be.
            context.write_str(if math.display_math {
                "<span class=\"md-math md-math-display\">"
            } else {
                "<span class=\"md-math\">"
            })?;
            context.escape(math.literal.trim())?;
            context.write_str("</span>")?;
        }
        NodeValue::MathBlock(math) if entering => write_math_block(context, node, &math.literal)?,
        NodeValue::FrontMatter(text) if entering => write_front_matter(context, node, text)?,
        NodeValue::Alert(alert) => write_alert(context, node, alert, entering)?,
        NodeValue::TaskItem(item) => write_task(context, node, item, entering)?,
        NodeValue::Table(_) => {
            if entering {
                context.cr()?;
                context.write_str("<div class=\"md-table\">")?;
            }
            format_node_default(context, node, entering)?;
            if !entering {
                context.write_str("</div>\n")?;
            }
        }
        NodeValue::FootnoteReference(reference) if entering => {
            write_footnote_reference(context, reference)?;
        }
        NodeValue::FootnoteDefinition(definition) => {
            write_footnote(context, node, definition, entering)?;
        }
        NodeValue::Paragraph => {
            if let Some(tex) = only_display_math(node) {
                if entering {
                    write_math_block(context, node, &tex)?;
                }
                return Ok(ChildRendering::Skip);
            }
            if let (false, Some(definition)) = (entering, footnote_ending_with(node)) {
                write_back_links(context, &definition)?;
            }
            return format_node_default(context, node, entering);
        }
        NodeValue::LineBreak
        | NodeValue::Code(_)
        | NodeValue::HtmlInline(_)
        | NodeValue::HtmlBlock(_)
        | NodeValue::CodeBlock(_)
        | NodeValue::Math(_)
        | NodeValue::MathBlock(_)
        | NodeValue::FrontMatter(_)
        | NodeValue::FootnoteReference(_) => {}
        _ => return format_node_default(context, node, entering),
    }
    Ok(ChildRendering::HTML)
}

/// Nodes whose raw HTML must end inside them.
fn is_container(value: &NodeValue) -> bool {
    adds_depth(value)
        || matches!(
            value,
            NodeValue::Document
                | NodeValue::Item(_)
                | NodeValue::TaskItem(_)
                | NodeValue::Paragraph
                | NodeValue::Heading(_)
                | NodeValue::TableCell
        )
}

/// Containers that can hold their own kind without end.
fn adds_depth(value: &NodeValue) -> bool {
    matches!(
        value,
        NodeValue::BlockQuote
            | NodeValue::List(_)
            | NodeValue::Alert(_)
            | NodeValue::FootnoteDefinition(_)
            | NodeValue::Emph(_)
            | NodeValue::Strong(_)
            | NodeValue::Strikethrough(_)
            | NodeValue::Link(_)
    )
}

impl State<'_> {
    /// Returns whether to write the container's tags.
    fn enter(&mut self, value: &NodeValue) -> bool {
        self.raw.enter_scope();
        let written = match value {
            // An item without its list, or the other way round, would be malformed.
            NodeValue::Item(_) | NodeValue::TaskItem(_) => {
                self.containers.last().copied().unwrap_or(true)
            }
            value if adds_depth(value) => {
                self.depth += 1;
                self.depth <= MAX_DEPTH
            }
            _ => true,
        };
        self.containers.push(written);
        written
    }

    fn leave(&mut self, value: &NodeValue) -> bool {
        if adds_depth(value) {
            self.depth -= 1;
        }
        self.containers.pop().unwrap_or(true)
    }
}

fn write_raw(
    context: &mut Ctx<'_, '_, '_>,
    write: impl FnOnce(&mut RawHtml, &mut Images<'_>, &mut String),
) -> fmt::Result {
    let mut out = String::new();
    let state = &mut context.user;
    write(&mut state.raw, &mut state.output.images, &mut out);
    context.write_str(&out)
}

fn write_html(context: &mut Ctx<'_, '_, '_>, html: &str, sourcepos: Option<String>) -> fmt::Result {
    let mut out = String::with_capacity(html.len());
    let State {
        output, raw, links, ..
    } = &mut context.user;
    let surroundings = Surroundings {
        images: &mut output.images,
        outline: &mut output.outline,
        sourcepos,
        in_link: *links > 0,
    };
    raw.write(html, surroundings, &mut out);
    context.write_str(&out)
}

fn tag(context: &mut Ctx<'_, '_, '_>, name: &str, entering: bool) -> fmt::Result {
    let slash = if entering { "" } else { "/" };
    write!(context, "<{slash}{name}>")
}

fn write_link(context: &mut Ctx<'_, '_, '_>, link: &NodeLink, entering: bool) -> fmt::Result {
    if !entering {
        context.user.links -= 1;
        return context.write_str("</a>");
    }
    context.user.links += 1;
    // Without its title: a tooltip could name another destination than the real one.
    context.write_str("<a")?;
    if let Some(href) = link_href(&link.url) {
        write!(context, " href=\"{}\"", escaped(&href))?;
    }
    context.write_str(">")
}

fn write_image(context: &mut Ctx<'_, '_, '_>, link: &NodeLink, entering: bool) -> Rendering {
    if entering {
        let in_link = context.user.links > 0 || context.user.raw.in_link();
        let title = if link.title.is_empty() || in_link {
            String::new()
        } else {
            format!(" title=\"{}\"", escaped(&link.title))
        };
        let images = &mut context.user.output.images;
        let markup = images.markup(Some(&link.url), None, &title);
        context.write_str(&markup.before)?;
        context.user.image_ends.push(markup.after);
        // The description, as text.
        return Ok(ChildRendering::Plain);
    }
    let end = context.user.image_ends.pop().unwrap_or_default();
    context.write_str(&end)?;
    Ok(ChildRendering::HTML)
}

fn write_code_block(
    context: &mut Ctx<'_, '_, '_>,
    node: Node<'_>,
    code: &NodeCodeBlock,
) -> fmt::Result {
    let lang = language(&code.info);
    if lang.eq_ignore_ascii_case("math") {
        return write_math_block(context, node, &code.literal);
    }
    context.cr()?;
    if lang.eq_ignore_ascii_case("mermaid") {
        let output = &mut context.user.output;
        let blocked = !output.images.remote_allowed() && mermaid::mentions_remote(&code.literal);
        if blocked {
            output.images.count_blocked();
        } else {
            output.has_mermaid = true;
        }
        context.write_str(if blocked {
            "<div class=\"md-mermaid md-mermaid-blocked\""
        } else {
            "<div class=\"md-mermaid\""
        })?;
    } else {
        context.write_str("<div class=\"md-code\"")?;
        if !lang.is_empty() {
            write!(context, " data-lang=\"{}\"", escaped(&lang.to_lowercase()))?;
        }
    }
    render_sourcepos(context, node)?;
    context.write_str("><pre><code>")?;
    match context.user.code.remove(&address(node)) {
        Some(html) => context.write_str(&html)?,
        None => context.escape(&code.literal)?,
    }
    context.write_str("</code></pre></div>\n")
}

fn write_math_block(context: &mut Ctx<'_, '_, '_>, node: Node<'_>, tex: &str) -> fmt::Result {
    context.user.output.has_math = true;
    context.cr()?;
    context.write_str("<div class=\"md-math md-math-display\"")?;
    render_sourcepos(context, node)?;
    context.write_str(">")?;
    context.escape(tex.trim())?;
    context.write_str("</div>\n")
}

fn write_front_matter(context: &mut Ctx<'_, '_, '_>, node: Node<'_>, text: &str) -> fmt::Result {
    let mut lines: Vec<_> = text.trim_end().lines().skip(1).collect();
    lines.pop();
    if lines.iter().all(|line| line.trim().is_empty()) {
        return Ok(());
    }
    context.write_str("<details class=\"md-frontmatter\"")?;
    render_sourcepos(context, node)?;
    context.write_str("><summary>Frontmatter</summary><pre><code>")?;
    context.escape(&lines.join("\n"))?;
    context.write_str("</code></pre></details>\n")
}

fn write_alert(
    context: &mut Ctx<'_, '_, '_>,
    node: Node<'_>,
    alert: &NodeAlert,
    entering: bool,
) -> fmt::Result {
    context.cr()?;
    if !entering {
        return context.write_str("</div>\n");
    }
    let kind = match alert.alert_type {
        AlertType::Tip => "tip",
        AlertType::Important => "important",
        AlertType::Warning => "warning",
        AlertType::Caution => "caution",
        _ => "note",
    };
    write!(context, "<div class=\"md-alert md-alert-{kind}\"")?;
    render_sourcepos(context, node)?;
    context.write_str(">\n<p class=\"md-alert-title\">")?;
    let title = alert.title.as_deref();
    context.escape(title.unwrap_or(alert.alert_type.default_title()))?;
    context.write_str("</p>\n")
}

fn write_task(
    context: &mut Ctx<'_, '_, '_>,
    node: Node<'_>,
    item: &NodeTaskItem,
    entering: bool,
) -> fmt::Result {
    if !entering {
        return context.write_str("</li>\n");
    }
    context.cr()?;
    context.write_str("<li class=\"md-task\"")?;
    render_sourcepos(context, node)?;
    context.write_str("><input type=\"checkbox\"")?;
    if item.symbol.is_some() {
        context.write_str(" checked=\"\"")?;
    }
    context.write_str(" disabled=\"\"> ")
}

// Footnote ids are made from numbers, not from the names in the document, and hold
// a colon, which a heading's id never does. So they cannot meet any other id.

fn write_footnote_reference(
    context: &mut Ctx<'_, '_, '_>,
    reference: &NodeFootnoteReference,
) -> fmt::Result {
    let NodeFootnoteReference { ix, ref_num, .. } = reference;
    write!(
        context,
        "<sup class=\"md-footnote-ref\"><a href=\"#fn:{ix}\""
    )?;
    if *ref_num <= MAX_BACK_LINKS {
        write!(context, " id=\"md-fnref:{ix}:{ref_num}\"")?;
    }
    write!(context, ">{ix}</a></sup>")
}

fn write_footnote(
    context: &mut Ctx<'_, '_, '_>,
    node: Node<'_>,
    definition: &NodeFootnoteDefinition,
    entering: bool,
) -> fmt::Result {
    if !entering {
        if node.last_child().is_none_or(|last| !is_paragraph(last)) {
            write_back_links(context, definition)?;
        }
        return context.write_str("</li>\n");
    }
    // HTML from the body that was left open must not swallow the footnotes.
    if context.user.footnotes == 0 {
        context.cr()?;
        context.write_str("<section class=\"md-footnotes\">\n<ol>\n")?;
    }
    context.user.footnotes += 1;
    let ix = context.user.footnotes;
    write!(context, "<li id=\"md-fn:{ix}\"")?;
    render_sourcepos(context, node)?;
    context.write_str(">\n")
}

fn write_back_links(
    context: &mut Ctx<'_, '_, '_>,
    definition: &NodeFootnoteDefinition,
) -> fmt::Result {
    let ix = context.user.footnotes;
    for reference in 1..=definition.total_references.min(MAX_BACK_LINKS) {
        write!(
            context,
            " <a class=\"md-footnote-back\" href=\"#fnref:{ix}:{reference}\" \
             aria-label=\"Back to reference {ix}\">↩\u{fe0e}</a>"
        )?;
    }
    Ok(())
}

/// The formula of a paragraph that holds only `$$…$$`. It becomes a block.
fn only_display_math(paragraph: Node<'_>) -> Option<String> {
    let only = paragraph.first_child()?;
    if only.next_sibling().is_some() || footnote_ending_with(paragraph).is_some() {
        return None;
    }
    match &only.data().value {
        NodeValue::Math(math) if math.display_math => Some(math.literal.clone()),
        _ => None,
    }
}

/// The footnote that ends with this paragraph; its back links go on the last line.
fn footnote_ending_with(paragraph: Node<'_>) -> Option<NodeFootnoteDefinition> {
    if paragraph.next_sibling().is_some() {
        return None;
    }
    match &paragraph.parent()?.data().value {
        NodeValue::FootnoteDefinition(definition) => Some(definition.clone()),
        _ => None,
    }
}

fn is_paragraph(node: Node<'_>) -> bool {
    matches!(node.data().value, NodeValue::Paragraph)
}

#[cfg(test)]
mod tests {
    use super::language;

    #[test]
    fn languages() {
        for (info, lang) in [
            ("rust", "rust"),
            ("rust,ignore", "rust"),
            ("js {1,3-4}", "js"),
            ("js{1}", "js"),
            ("{.python .numberLines}", "python"),
            ("{r, echo=FALSE}", "r"),
            ("diff:src/a.rs", "diff"),
            ("c++", "c++"),
            ("\"><b>", ""),
            ("", ""),
        ] {
            assert_eq!(language(info), lang, "{info}");
        }
    }
}
