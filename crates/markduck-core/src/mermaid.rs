//! Finds out whether drawing a diagram could contact a server.

use crate::entities;

/// True if the source mentions anything that might be a remote address. Diagrams
/// can hold images, links, CSS and HTML, each with its own way to disguise one,
/// so this looks for the ingredients instead of parsing. Being wrong costs a click.
pub(crate) fn mentions_remote(source: &str) -> bool {
    // Decoding can uncover another layer.
    let mut text = source.to_owned();
    for _ in 0..3 {
        // Mermaid writes `#58;` for `&#58;`.
        let html = entities::decode(&text);
        let decoded = entities::decode(&html.replace("&#", "#").replace('#', "&#"));
        let decoded = decoded.replace("&#", "#");
        if decoded == text {
            break;
        }
        text = decoded;
    }
    // Browsers ignore these inside addresses.
    text.retain(|c| !matches!(c, '\t' | '\n' | '\r'));
    text.make_ascii_lowercase();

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
        ] {
            assert!(mentions_remote(source), "{source}");
        }
    }
}
