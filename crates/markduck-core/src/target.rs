//! Decides where a link or image reference points, by looking at the string only.
//!
//! The rules are the same on every host system: a document written on Windows
//! must not become more dangerous, or less readable, when opened on Linux.

/// Where a link or image reference points. Shared by the renderer and the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// `#heading`, percent-decoded, without the `#`. Empty for the top of the document.
    Fragment(String),
    /// `http:`, `https:` or `mailto:`, without surrounding or embedded whitespace
    /// that a browser would ignore, otherwise unchanged.
    External(String),
    /// A path on this machine, percent-decoded; may be relative.
    Local {
        path: String,
        fragment: Option<String>,
    },
    /// `\\server\share`, `//server/…`, `file://server/…`. Never touched.
    Network(String),
    /// Any other scheme. Does nothing.
    Unsupported(String),
}

pub fn classify(href: &str) -> Target {
    let href = strip_ignored(href);
    if let Some(fragment) = href.strip_prefix('#') {
        return Target::Fragment(percent_decode(fragment));
    }
    // Before schemes, because `C:` looks like one.
    if starts_with_drive(&href) {
        return path_target(&href, &href, false);
    }
    let Some((scheme, rest)) = split_scheme(&href) else {
        return path_target(&href, &href, false);
    };
    match scheme.to_ascii_lowercase().as_str() {
        "http" | "https" | "mailto" if !rest.trim_matches(is_separator).is_empty() => {
            Target::External(href)
        }
        "file" => file_target(&href, rest),
        _ => Target::Unsupported(href),
    }
}

/// An `http` or `https` address as `scheme://…`, however sloppily it was
/// written. Browsers accept `https:/x` and `HTTPS:\\x`; so must we, or such a
/// reference would slip past the remote image block.
pub(crate) fn web_url(href: &str) -> Option<String> {
    let (scheme, rest) = split_scheme(href)?;
    let scheme = scheme.to_ascii_lowercase();
    matches!(scheme.as_str(), "http" | "https")
        .then(|| format!("{scheme}://{}", rest.trim_start_matches(is_separator)))
}

/// Drops what the URL standard tells browsers to ignore: control characters and
/// spaces around the address, tabs and newlines anywhere.
pub(crate) fn strip_ignored(href: &str) -> String {
    href.trim_matches(|c: char| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .collect()
}

/// Splits `scheme:rest`. The scheme keeps its original case.
pub(crate) fn split_scheme(href: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = href.split_once(':')?;
    let mut bytes = scheme.bytes();
    let valid = bytes.next().is_some_and(|b| b.is_ascii_alphabetic())
        && bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'));
    valid.then_some((scheme, rest))
}

fn file_target(href: &str, rest: &str) -> Target {
    let mut separators = rest.char_indices().filter(|&(_, c)| is_separator(c));
    let has_authority = separators.next().is_some_and(|(i, _)| i == 0)
        && separators.next().is_some_and(|(i, _)| i == 1);
    if !has_authority {
        return path_target(href, rest, true);
    }
    let rest = &rest[2..];
    // `file://C:/x` is common and wrong; browsers read the drive as part of the path.
    if starts_with_drive(rest) {
        return path_target(href, rest, true);
    }
    let end = rest
        .find(|c| is_separator(c) || matches!(c, '?' | '#'))
        .unwrap_or(rest.len());
    let (host, path) = rest.split_at(end);
    if host.is_empty() || host.eq_ignore_ascii_case("localhost") {
        path_target(href, path, true)
    } else {
        Target::Network(href.to_owned())
    }
}

/// `href` is the whole reference, kept for display; `raw` is its path part with
/// any query and fragment.
fn path_target(href: &str, raw: &str, from_file_url: bool) -> Target {
    if is_network_path(raw) {
        return Target::Network(href.to_owned());
    }
    let (raw, fragment) = match raw.split_once('#') {
        Some((path, fragment)) => (path, Some(percent_decode(fragment))),
        None => (raw, None),
    };
    let raw = raw.split_once('?').map_or(raw, |(path, _query)| path);
    let mut path = percent_decode(raw);
    // Again after decoding: `%5C%5Cserver` is just as much a network path.
    if is_network_path(&path) {
        return Target::Network(href.to_owned());
    }
    if path.chars().any(char::is_control) {
        return Target::Unsupported(href.to_owned());
    }
    if from_file_url {
        if path.starts_with(is_separator) && starts_with_drive(&path[1..]) {
            path.remove(0);
        }
        if starts_with_drive(&path) {
            path.replace_range(1..2, ":");
        }
    }
    if path.is_empty() {
        return if from_file_url {
            Target::Unsupported(href.to_owned())
        } else {
            Target::Fragment(fragment.unwrap_or_default())
        };
    }
    Target::Local {
        path,
        fragment: fragment.filter(|f| !f.is_empty()),
    }
}

/// Anything Windows would resolve through the network or the device namespace:
/// `\\server`, `//server`, `/\server`, `\\?\…`, `\\.\…` and `\??\…`.
fn is_network_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    let separator = |i: usize| matches!(bytes.get(i), Some(b'/' | b'\\'));
    separator(0) && (separator(1) || (bytes[1..].starts_with(b"??") && separator(3)))
}

/// `C:` or, as old `file:` URLs have it, `C|`, followed by a separator or nothing.
/// A bare `C:x` counts too: one-letter schemes do not exist.
fn starts_with_drive(path: &str) -> bool {
    let bytes = path.as_bytes();
    let boundary = matches!(bytes.get(2), None | Some(b'/' | b'\\' | b'?' | b'#'));
    bytes.first().is_some_and(u8::is_ascii_alphabetic)
        && (bytes.get(1) == Some(&b':') || (bytes.get(1) == Some(&b'|') && boundary))
}

fn is_separator(c: char) -> bool {
    matches!(c, '/' | '\\')
}

/// Decodes `%XX`. Malformed escapes stay as they are, and so does the whole
/// string if the result would not be UTF-8: it then names a file literally.
pub(crate) fn percent_decode(text: &str) -> String {
    if !text.contains('%') {
        return text.to_owned();
    }
    let hex = |b: Option<&u8>| b.and_then(|&b| char::from(b).to_digit(16));
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match (bytes[i], hex(bytes.get(i + 1)), hex(bytes.get(i + 2))) {
            (b'%', Some(high), Some(low)) => {
                out.push((high * 16 + low) as u8);
                i += 3;
            }
            (byte, ..) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local(path: &str) -> Target {
        Target::Local {
            path: path.into(),
            fragment: None,
        }
    }

    #[test]
    fn fragments() {
        assert_eq!(classify("#install"), Target::Fragment("install".into()));
        assert_eq!(classify("#caf%C3%A9"), Target::Fragment("café".into()));
        assert_eq!(classify("#"), Target::Fragment(String::new()));
        assert_eq!(classify(""), Target::Fragment(String::new()));
        assert_eq!(classify("?plain=1#x"), Target::Fragment("x".into()));
        assert_eq!(classify("#a//b"), Target::Fragment("a//b".into()));
    }

    #[test]
    fn external() {
        for href in [
            "https://example.com/a?b=1&c=%20#d",
            "http://example.com",
            "HTTPS://EXAMPLE.com",
            "mailto:duck@example.com?subject=Hi",
            "https:/example.com",
            r"https:\\example.com",
        ] {
            assert_eq!(classify(href), Target::External(href.into()), "{href}");
        }
        assert_eq!(
            classify(" \u{1}ht\ntps://exa\tmple.com \r\n"),
            Target::External("https://example.com".into())
        );
        assert_eq!(classify("http://"), Target::Unsupported("http://".into()));
    }

    #[test]
    fn local_paths() {
        for (href, path) in [
            ("docs/a.md", "docs/a.md"),
            ("./a.md", "./a.md"),
            ("../a%20b.md", "../a b.md"),
            ("a.md?raw=true", "a.md"),
            ("a%3Fb%23c.md", "a?b#c.md"),
            ("100%.md", "100%.md"),
            ("%zz%4", "%zz%4"),
            ("%FF.md", "%FF.md"),
            ("/etc/hosts", "/etc/hosts"),
            (r"docs\a.md", r"docs\a.md"),
            ("日本.md", "日本.md"),
            ("a b:c.md", "a b:c.md"),
            ("./note:x.md", "./note:x.md"),
        ] {
            assert_eq!(classify(href), local(path), "{href}");
        }
        assert_eq!(
            classify("a.md?x=1#some%20part"),
            Target::Local {
                path: "a.md".into(),
                fragment: Some("some part".into())
            }
        );
        assert_eq!(classify("a.md#"), local("a.md"));
    }

    #[test]
    fn windows_drives() {
        for (href, path) in [
            (r"C:\docs\a.md", r"C:\docs\a.md"),
            ("C:/docs/a%20b.md", "C:/docs/a b.md"),
            ("c:a.md", "c:a.md"),
            ("file:///C:/docs/a.md", "C:/docs/a.md"),
            ("file:///C|/docs/a.md", "C:/docs/a.md"),
            ("file:///C%3A/docs/a.md", "C:/docs/a.md"),
            ("file://C:/docs/a.md", "C:/docs/a.md"),
            (r"file:C:\docs\a.md", r"C:\docs\a.md"),
            (r"file:\\\C:\docs\a.md", r"C:\docs\a.md"),
        ] {
            assert_eq!(classify(href), local(path), "{href}");
        }
    }

    #[test]
    fn file_urls() {
        for (href, path) in [
            ("file:///home/me/a.md", "/home/me/a.md"),
            ("FILE:///home/me/a%20b.md", "/home/me/a b.md"),
            ("file://localhost/home/a.md", "/home/a.md"),
            ("file:/home/a.md", "/home/a.md"),
        ] {
            assert_eq!(classify(href), local(path), "{href}");
        }
        assert_eq!(classify("file://"), Target::Unsupported("file://".into()));
    }

    #[test]
    fn network_paths() {
        for href in [
            r"\\server\share\a.png",
            "//server/share/a.png",
            r"/\server\share",
            r"\/server/share",
            "//example.com/a.png",
            r"\\?\UNC\server\share",
            r"\\?\C:\a.png",
            r"\\.\pipe\x",
            "%5C%5Cserver%5Cshare",
            "%5c/server/share",
            "/%2Fserver/share",
            "/%5Cserver/share",
            "/%3F%3F/UNC/server/share",
            "file://server/share/a.png",
            r"file:\\server\share",
            "file:////server/share",
            "file://///server/share",
            r"file:///\server\share",
            "file:///%5C%5Cserver/share",
            "file:///%2Fserver/share",
            "file://localhost//server/share",
            "file://%6Cocalhost/x",
            "FiLe://server",
        ] {
            assert_eq!(classify(href), Target::Network(href.into()), "{href}");
        }
        assert_eq!(
            classify(" /\t/server/x"),
            Target::Network("//server/x".into())
        );
    }

    #[test]
    fn unsupported() {
        for href in [
            "javascript:alert(1)",
            "JaVaScRiPt:alert(1)",
            "vbscript:x",
            "data:text/html,x",
            "smb://server/share",
            "ftp://example.com",
            "tel:123",
            "blob:x",
            "ms-msdt:/id",
            "a%00b.md",
            "a%0Ab.md",
            "file:///a%00b",
        ] {
            assert_eq!(classify(href), Target::Unsupported(href.into()), "{href}");
        }
        assert_eq!(
            classify("\u{1}java\nscript:alert(1)"),
            Target::Unsupported("javascript:alert(1)".into())
        );
    }

    #[test]
    fn web_urls_are_normalised() {
        for (href, url) in [
            ("https:/x/y", "https://x/y"),
            (r"HTTPS:\\x\y", r"https://x\y"),
            ("http:x", "http://x"),
        ] {
            assert_eq!(web_url(href).as_deref(), Some(url), "{href}");
        }
        assert_eq!(web_url("ftp://x"), None);
    }
}
