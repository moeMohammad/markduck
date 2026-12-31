//! Tells money and shell variables from mathematics.
//!
//! The parser takes `$` signs at their word: in ``It costs $10, and `$PATH` ``
//! it finds a formula, and one stray `$$` line turns the rest of the document into
//! another. Such mistakes are easy to see in the result, so they are escaped in the
//! source and the document is parsed again.

use comrak::nodes::{LineColumn, Node, NodeMath, NodeValue};

/// Escapes every `$` that began something which is no formula. `None` if there is
/// nothing to correct.
pub(crate) fn correct(root: Node<'_>, text: &str) -> Option<String> {
    let mut signs: Vec<(LineColumn, usize)> = Vec::new();
    for node in root.descendants() {
        let data = node.data();
        match &data.value {
            NodeValue::MathBlock(math) if !math.closed => signs.push((data.sourcepos.start, 2)),
            NodeValue::Math(math) if is_mistaken(node, math) => {
                signs.push((data.sourcepos.start, 1));
            }
            _ => {}
        }
    }
    if signs.is_empty() {
        return None;
    }

    let mut line_starts = vec![0];
    line_starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
    let mut offsets: Vec<_> = signs
        .into_iter()
        .filter_map(|(at, count)| {
            let line = line_starts.get(at.line.checked_sub(1)?)?;
            let start = line + at.column.checked_sub(1)?;
            let found = text.get(start..start + count)?;
            found
                .bytes()
                .all(|b| b == b'$')
                .then_some(start..start + count)
        })
        .flatten()
        .collect();
    offsets.sort_unstable();
    offsets.dedup();
    if offsets.is_empty() {
        return None;
    }

    let mut corrected = String::with_capacity(text.len() + offsets.len());
    let mut last = 0;
    for offset in offsets {
        corrected.push_str(&text[last..offset]);
        corrected.push('\\');
        last = offset;
    }
    corrected.push_str(&text[last..]);
    Some(corrected)
}

fn is_mistaken(node: Node<'_>, math: &NodeMath) -> bool {
    math.dollar_math && !math.display_math && (math.literal.contains('`') || runs_into_word(node))
}

/// `$HOME/$USER`: a formula does not end right before a word. Except in "the `$n$`th".
fn runs_into_word(math: Node<'_>) -> bool {
    let Some(next) = math.next_sibling() else {
        return false;
    };
    let data = next.data();
    let NodeValue::Text(text) = &data.value else {
        return false;
    };
    let is_ordinal = ["th", "st", "nd", "rd", "s"].iter().any(|ending| {
        text.strip_prefix(ending)
            .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
    });
    text.starts_with(|c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '{')) && !is_ordinal
}
