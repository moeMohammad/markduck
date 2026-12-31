//! Text → syntax tree.

use std::time::{Duration, Instant};

use comrak::nodes::Node;
use comrak::{try_parse_document, Arena, Options, ParseCancelled};

use crate::dollars;

/// Only a document built to be slow comes near this.
const TIME_LIMIT: Duration = Duration::from_secs(10);

/// One correction can uncover the next, as in `$A/$B/$C`.
const MAX_CORRECTIONS: usize = 5;

/// Parses the text and hands the tree to `then`. A tree is far larger than its text,
/// so each is freed before the next one or the result of `then` is used.
pub(crate) fn with_tree<T>(
    text: &str,
    then: impl FnOnce(Node<'_>) -> T,
) -> Result<T, ParseCancelled> {
    let deadline = Instant::now() + TIME_LIMIT;
    let late = || Instant::now() > deadline;
    let mut options = options();
    options.extension.front_matter_delimiter = front_matter_delimiter(text).map(str::to_owned);

    let mut corrected: Option<String> = None;
    for _ in 0..MAX_CORRECTIONS {
        let text = corrected.as_deref().unwrap_or(text);
        let arena = Arena::new();
        let root = try_parse_document(&arena, text, &options, &late)?;
        match dollars::correct(root, text) {
            Some(better) => corrected = Some(better),
            None => return Ok(then(root)),
        }
    }
    let arena = Arena::new();
    let text = corrected.as_deref().unwrap_or(text);
    Ok(then(try_parse_document(&arena, text, &options, &late)?))
}

pub(crate) fn options() -> Options<'static> {
    let mut options = Options::default();
    let extension = &mut options.extension;
    extension.table = true;
    extension.tasklist = true;
    extension.strikethrough = true;
    extension.autolink = true;
    extension.footnotes = true;
    extension.alerts = true;
    extension.shortcodes = true;
    extension.math_dollars = true;
    extension.math_dollars_block = true;
    extension.math_code = true;
    options.render.sourcepos = true;
    options
}

/// `---` or `+++` if the document starts with frontmatter. A document may also
/// begin with a horizontal rule, so the block has to look like data.
fn front_matter_delimiter(text: &str) -> Option<&'static str> {
    let mut lines = text.lines();
    let delimiter = match lines.next()?.trim_end() {
        "---" => "---",
        "+++" => "+++",
        _ => return None,
    };
    let mut looks_like_data = false;
    let mut first = true;
    for line in lines {
        if line.trim_end() == delimiter {
            return looks_like_data.then_some(delimiter);
        }
        let line = line.trim();
        if first && !line.starts_with('#') {
            first = false;
            let separator = if delimiter == "---" { ':' } else { '=' };
            looks_like_data = line.contains(separator) || line.starts_with('[');
            if !looks_like_data {
                return None;
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::front_matter_delimiter;

    #[test]
    fn front_matter_must_look_like_data() {
        for (text, expected) in [
            ("---\ntitle: x\n---\n", Some("---")),
            ("---  \n# comment\ntitle: x\n---", Some("---")),
            ("+++\ntitle = \"x\"\n+++\n", Some("+++")),
            ("+++\n[extra]\na = 1\n+++\n", Some("+++")),
            ("---\n---\n", None),
            ("---\n\nText\n\n---\n", None),
            ("---\nJust text\n---\n", None),
            ("---\ntitle: x\n", None),
            ("----\na: b\n----\n", None),
            ("a: b\n---\n", None),
        ] {
            assert_eq!(front_matter_delimiter(text), expected, "{text:?}");
        }
    }
}
