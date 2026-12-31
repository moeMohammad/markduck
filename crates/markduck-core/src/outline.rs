//! Headings, and the ids that links to them use.

use comrak::nodes::{Node, NodeValue};
use comrak::Anchorizer;

use crate::Heading;

/// Every id from a document starts with this, so none can match one of the app's.
pub(crate) const ID_PREFIX: &str = "md-";

#[derive(Default)]
pub(crate) struct Outline {
    pub(crate) headings: Vec<Heading>,
    slugs: Anchorizer,
    unnamed: usize,
}

impl Outline {
    /// Records a heading and returns its id. `slug_source` is what the id is made
    /// from, with the spaces at its ends, as each of them becomes a dash. `None` if
    /// the heading has nothing to show or to link to.
    pub(crate) fn add(&mut self, level: u8, text: &str, slug_source: &str) -> Option<String> {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            return None;
        }
        let id = if slug_source.is_empty() {
            // Only a picture. On GitHub it has no id, so it must not use up one that
            // a later heading has there. No slug holds a colon.
            self.unnamed += 1;
            format!("{ID_PREFIX}heading:{}", self.unnamed)
        } else {
            format!("{ID_PREFIX}{}", self.slugs.anchorize(slug_source))
        };
        self.add_with_id(level, text, id.clone());
        Some(id)
    }

    pub(crate) fn add_with_id(&mut self, level: u8, text: String, id: String) {
        self.headings.push(Heading { level, text, id });
    }
}

/// The text of a heading, once as shown and once as GitHub makes ids from it.
/// They differ for emoji codes: `:duck: Notes` is shown as `🦆 Notes`, but its id
/// is `duck-notes`. And GitHub drops line breaks from ids, but not the spaces
/// around a badge: `Notes [![badge](…)](…)` has the id `notes-`.
pub(crate) fn heading_text(heading: Node<'_>) -> (String, String) {
    let (mut text, mut slug) = (String::new(), String::new());
    let mut alt = String::new();
    let mut stack = vec![(heading, false)];
    while let Some((node, in_image)) = stack.pop() {
        let mut push = |shown: &str, slugged: &str| {
            if in_image {
                alt.push_str(shown);
            } else {
                text.push_str(shown);
                slug.push_str(slugged);
            }
        };
        match &node.data().value {
            NodeValue::Text(literal) => push(literal, literal),
            NodeValue::Code(code) => push(&code.literal, &code.literal),
            NodeValue::Math(math) => push(&math.literal, &math.literal),
            NodeValue::ShortCode(short) => push(&short.emoji, &short.code),
            NodeValue::SoftBreak | NodeValue::LineBreak => push(" ", "\n"),
            value => {
                let in_image = in_image || matches!(value, NodeValue::Image(_));
                stack.extend(node.reverse_children().map(|child| (child, in_image)));
            }
        }
    }
    // A logo as the title: its description is better than nothing.
    if text.trim().is_empty() {
        return (alt, slug);
    }
    (text, slug)
}
