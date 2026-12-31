//! Character references, as far as they matter for addresses.
//!
//! Only used where the *meaning* of a value decides something. A reference that is
//! not known here stays literal text and is escaped on output, so the browser never
//! sees more in a value than we did.

const NAMED: &[(&str, char)] = &[
    ("amp", '&'),
    ("lt", '<'),
    ("gt", '>'),
    ("quot", '"'),
    ("apos", '\''),
    ("nbsp", '\u{a0}'),
    ("Tab", '\t'),
    ("NewLine", '\n'),
    ("colon", ':'),
    ("semi", ';'),
    ("comma", ','),
    ("period", '.'),
    ("sol", '/'),
    ("bsol", '\\'),
    ("num", '#'),
    ("quest", '?'),
    ("excl", '!'),
    ("equals", '='),
    ("percnt", '%'),
    ("plus", '+'),
    ("ast", '*'),
    ("commat", '@'),
    ("lowbar", '_'),
    ("hyphen", '\u{2010}'),
    ("lpar", '('),
    ("rpar", ')'),
    ("lsqb", '['),
    ("rsqb", ']'),
    ("lbrace", '{'),
    ("rbrace", '}'),
];

/// Decodes numeric references, with or without `;`, and the names above, also when
/// a `#` stands in front of them, as Mermaid writes them.
pub(crate) fn decode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        match reference(&rest[1..]) {
            Some((c, len)) => {
                out.push(c);
                rest = &rest[1 + len..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Reads what follows a `&`. Returns the character and the length it took.
fn reference(text: &str) -> Option<(char, usize)> {
    if let Some(number) = text.strip_prefix('#') {
        let (digits, radix, prefix) = match number.strip_prefix(['x', 'X']) {
            Some(hex) => (hex, 16, 2),
            None => (number, 10, 1),
        };
        let len = digits
            .bytes()
            .take_while(|b| char::from(*b).is_digit(radix))
            .count();
        if len > 0 {
            let code = u32::from_str_radix(&digits[..len], radix).unwrap_or(u32::MAX);
            let c = match code {
                0 => '\u{fffd}',
                code => char::from_u32(code).unwrap_or('\u{fffd}'),
            };
            let semicolon = usize::from(digits[len..].starts_with(';'));
            return Some((c, prefix + len + semicolon));
        }
        return named(number).map(|(c, len)| (c, len + 1));
    }
    named(text)
}

fn named(text: &str) -> Option<(char, usize)> {
    let len = text.bytes().take_while(u8::is_ascii_alphabetic).count();
    if !text[len..].starts_with(';') {
        return None;
    }
    let name = &text[..len];
    let &(_, c) = NAMED.iter().find(|(known, _)| *known == name)?;
    Some((c, len + 1))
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
            ("ü&lt;ü", "ü<ü"),
        ] {
            assert_eq!(decode(text), decoded, "{text}");
        }
    }
}
