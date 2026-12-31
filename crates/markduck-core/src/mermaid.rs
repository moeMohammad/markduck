//! Finds out whether drawing a diagram could contact a server.

use crate::entities;

/// Decoding can uncover another layer.
const LAYERS: usize = 3;

/// True if the source mentions anything that might be a remote address. Diagrams
/// can hold images, links, CSS, HTML, YAML and JSON, each with its own way to
/// disguise one, so this looks for the ingredients instead of parsing. Being wrong
/// costs a click.
pub(crate) fn mentions_remote(source: &str) -> bool {
    // Which part goes through which decoders, and in which order, is up to Mermaid.
    let mut readings = vec![source.to_owned()];
    let mut start = 0;
    for _ in 0..LAYERS {
        let end = readings.len();
        for i in start..end {
            for reading in [without_escapes(&readings[i]), decoded(&readings[i])] {
                if !readings.contains(&reading) {
                    readings.push(reading);
                }
            }
        }
        start = end;
    }
    readings.iter().any(|reading| names_address(reading))
}

/// Character references decoded. Mermaid also writes `#58;` for `&#58;`.
fn decoded(text: &str) -> String {
    let html = entities::decode(text);
    entities::decode(&html.replace("&#", "#").replace('#', "&#")).replace("&#", "#")
}

/// Removes what YAML, JSON and JavaScript strings write as `\n`, `\r` and `\t`,
/// because browsers ignore these characters inside addresses. Also continued
/// lines, and any other backslash that only protects the character after it.
/// Escapes with a number are left to [`has_escape`].
fn without_escapes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text.chars();
    while let Some(c) = rest.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match rest.clone().next() {
            Some('n' | 'r' | 't') => {
                rest.next();
            }
            // As [`joined`] does it, but only for this line.
            Some('\n' | '\r') => rest = rest.as_str().trim_start().chars(),
            Some('\\') => {
                rest.next();
                out.push('\\');
            }
            _ => {}
        }
    }
    out
}

/// Without tabs and line breaks, which browsers ignore inside addresses. The spaces
/// that begin a line go as well: in YAML they are indentation.
fn joined(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split(['\n', '\r']) {
        out.extend(line.trim_start().chars().filter(|c| *c != '\t'));
    }
    out
}

fn names_address(text: &str) -> bool {
    let text = joined(text).to_ascii_lowercase();
    [
        "//",
        r"\\",
        r"/\",
        r"\/",
        "http:",
        "https:",
        "ftp:/",
        "file:/",
        "url(",
        "@import",
        "image-set(",
    ]
    .iter()
    .any(|sign| text.contains(sign))
        || has_escape(&text)
}

/// CSS (`\75rl`) and JavaScript (`\x2f`, `\u002f`) escapes can spell any of the above.
fn has_escape(text: &str) -> bool {
    text.split('\\').skip(1).any(|rest| {
        let rest = rest.as_bytes();
        let hex = |i: usize| rest.get(i).is_some_and(u8::is_ascii_hexdigit);
        match rest.first() {
            Some(b'x') => hex(1) && hex(2),
            Some(b'u') => rest.get(1) == Some(&b'{') || (hex(1) && hex(2)),
            _ => hex(0) && hex(1),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_diagrams_are_drawn() {
        for source in [
            "graph TD\n  A[Start] --> B{Is it?}\n  B -->|Yes| C[/Input/]\n  B -->|No| D[\\Output\\]",
            "sequenceDiagram\n  Alice->>Bob: Profile: 1/2\n  Note over Bob: a<br/>b #35; #quot;x#quot;",
            "graph LR\n  A --> B\n  style A fill:#f9f,stroke:#333\n  %% comment",
            "classDef hot fill:#ff0000",
            "pie title Pets\n  \"Dogs\" : 386",
        ] {
            assert!(!mentions_remote(source), "{source}");
        }
    }

    #[test]
    fn anything_that_may_be_remote_is_held_back() {
        for source in [
            "A[<img src='https://x/y.png'>]",
            "A[<img src='HTTP:/x/y.png'>]",
            "A[<img src='http:x'>]",
            "A[<img src=//x/y.png>]",
            r"A[<img src='\\server\x.png'>]",
            r"A[<img src='/\x/y.png'>]",
            "A[<img src='ht\ntps:x'>]",
            "A[<img src='/\n/x'>]",
            "A@{ img: \"https://x/y.png\" }",
            "classDef a fill:URL(x)",
            "%%{init: {'themeCSS': '@import \"x\"'}}%%",
            r"%%{init: {'themeCSS': '\75rl(x)'}}%%",
            r#"%%{init: {"themeCSS": "\u0075rl(x)"}}%%"#,
            "A[<img src='https&colon;x'>]",
            "A[<img src='https&#58;x'>]",
            "A[<img src='https&#58x'>]",
            "A[<img src='https#58;x'>]",
            "A[<img src='https#colon;x'>]",
            "A[<img src='https&#x3a;x'>]",
            "A[<img src='&sol;&sol;x'>]",
            "A[<img src='&amp;#47;&amp;#47;x'>]",
            "A[<img src='#47;#x2F;x'>]",
            r#"A@{ img: "h\nttp:127.0.0.1/x.png" }"#,
            r#"A@{ img: "h\tt\rtp:127.0.0.1/x.png" }"#,
            r#"A@{ img: "/\n/x/y.png" }"#,
            r#"A@{ img: "h\x74tp:x/y.png" }"#,
            r#"A@{ img: "h\u0074tp:x/y.png" }"#,
            r#"A@{ img: "h\U00000074tp:x/y.png" }"#,
            "A@{ img: \"ht\\\n    tp:x/y.png\" }",
            "A@{\n  img: |\n    ht\n    tp:x/y.png\n}",
            r#"A["<img src='h\\nttp:x'>"]"#,
            r"A[<img src='http&\ncolon;x'>]",
            r"A[<img src='h&#92;nttp:x'>]",
            r"A[<img src='h&amp;#92;nttp:x'>]",
        ] {
            assert!(mentions_remote(source), "{source}");
        }
    }
}
