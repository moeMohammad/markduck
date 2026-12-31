//! Character references, as far as they matter for addresses.
//!
//! Only used where the *meaning* of a value decides something. Whatever is not
//! recognised stays literal text and is escaped on output, so the browser never
//! sees more in a value than we did.

use std::collections::HashMap;
use std::sync::LazyLock;

/// All of HTML's names, without `&` and `;`. The few that also work without a
/// semicolon stand for nothing that matters in an address.
static NAMED: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
    let names = ::entities::ENTITIES.iter();
    names
        .filter_map(|e| Some((e.entity.strip_prefix('&')?.strip_suffix(';')?, e.characters)))
        .collect()
});

/// Decodes numeric references, with or without `;`, and named ones, also when a `#`
/// stands in front of the name, as Mermaid writes them.
pub(crate) fn decode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        rest = &rest[start + 1..];
        let number = rest.strip_prefix('#');
        if let Some((c, after)) = number.and_then(numeric) {
            out.push(c);
            rest = after;
        } else if let Some((characters, after)) = named(number.unwrap_or(rest)) {
            out.push_str(characters);
            rest = after;
        } else {
            out.push('&');
        }
    }
    out.push_str(rest);
    out
}

/// Reads what follows `&#`. Returns the character and the text after it.
fn numeric(text: &str) -> Option<(char, &str)> {
    let (digits, radix) = match text.strip_prefix(['x', 'X']) {
        Some(hex) => (hex, 16),
        None => (text, 10),
    };
    let len = digits
        .bytes()
        .take_while(|b| char::from(*b).is_digit(radix))
        .count();
    if len == 0 {
        return None;
    }
    let (digits, after) = digits.split_at(len);
    let code = u32::from_str_radix(digits, radix)
        .ok()
        .filter(|code| *code != 0);
    let c = code.and_then(char::from_u32).unwrap_or('\u{fffd}');
    Some((c, after.strip_prefix(';').unwrap_or(after)))
}

/// Reads a name and its semicolon.
fn named(text: &str) -> Option<(&'static str, &str)> {
    let len = text.bytes().take_while(u8::is_ascii_alphanumeric).count();
    let after = text[len..].strip_prefix(';')?;
    Some((NAMED.get(&text[..len])?, after))
}

#[cfg(test)]
mod tests {
    use super::decode;

    #[test]
    fn references() {
        for (text, decoded) in [
            ("a&amp;b", "a&b"),
            ("&#58;&#x3A;&#X3a&#58x", "::::x"),
            ("&colon;&sol;&#colon;", ":/:"),
            ("&#0;&#xFFFFFFFFFF;", "\u{fffd}\u{fffd}"),
            ("?a=1&b=2&amp", "?a=1&b=2&amp"),
            ("&unknown;&#;&", "&unknown;&#;&"),
            ("ü&lt;ü&ouml;&frac12;", "ü<üö½"),
        ] {
            assert_eq!(decode(text), decoded, "{text}");
        }
    }
}
