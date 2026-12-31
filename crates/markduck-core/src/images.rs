//! Decides for every image whether it is shown, held back or dropped.

use crate::escape::push_escaped;
use crate::target::{classify, strip_ignored, web_url, Target};
use crate::ImageResolver;

/// Image formats a `data:` address may hold.
const DATA_TYPES: [&str; 9] = [
    "png", "jpeg", "jpg", "gif", "webp", "avif", "bmp", "x-icon", "svg+xml",
];

pub(crate) struct Images<'a> {
    allow_remote: bool,
    resolve: Option<ImageResolver<'a>>,
    /// Remote references held back that allowing remote images would load.
    pub(crate) blocked: usize,
    /// Inside a `<picture>`: whether it has been counted already. Its sources are
    /// variants of one image.
    picture: Option<bool>,
}

/// What an `<img>` or `![]()` becomes. The description goes between the two parts.
pub(crate) struct ImageMarkup {
    pub(crate) before: String,
    pub(crate) after: String,
}

enum Source {
    Show(String),
    /// Waits for the reader's permission.
    Blocked(String),
    /// On a network path. Loading it could give away the reader's Windows login, so
    /// there is nothing to offer.
    Never(String),
    Drop,
}

impl<'a> Images<'a> {
    pub(crate) fn new(allow_remote: bool, resolve: Option<ImageResolver<'a>>) -> Self {
        Self {
            allow_remote,
            resolve,
            blocked: 0,
            picture: None,
        }
    }

    pub(crate) fn enter_picture(&mut self) {
        self.picture = Some(false);
    }

    pub(crate) fn leave_picture(&mut self) {
        self.picture = None;
    }

    pub(crate) fn in_picture(&self) -> bool {
        self.picture.is_some()
    }

    /// Counts something held back, once per picture.
    pub(crate) fn count_blocked(&mut self) {
        if self.picture == Some(true) {
            return;
        }
        if let Some(counted) = &mut self.picture {
            *counted = true;
        }
        self.blocked += 1;
    }

    pub(crate) fn remote_allowed(&self) -> bool {
        self.allow_remote
    }

    /// `attributes` are further, already escaped attributes such as ` title="…"`.
    pub(crate) fn markup(
        &mut self,
        src: Option<&str>,
        srcset: Option<&str>,
        attributes: &str,
    ) -> ImageMarkup {
        // An image with several addresses is still one image.
        let outside = self.picture.is_none();
        if outside {
            self.enter_picture();
        }
        let markup = self.markup_in_picture(src, srcset, attributes);
        if outside {
            self.leave_picture();
        }
        markup
    }

    fn markup_in_picture(
        &mut self,
        src: Option<&str>,
        srcset: Option<&str>,
        attributes: &str,
    ) -> ImageMarkup {
        let (srcset, held_back) = srcset.map_or((None, None), |value| self.srcset(value));
        let source = match src.map(|src| self.source(src)) {
            Some(source) => source,
            None if srcset.is_none() => held_back.unwrap_or(Source::Drop),
            None => Source::Drop,
        };
        if matches!(source, Source::Blocked(_)) {
            self.count_blocked();
        }
        if let Source::Blocked(url) | Source::Never(url) = source {
            let mut before = String::from("<span class=\"md-remote-image\" data-src=\"");
            push_escaped(&mut before, &url);
            before.push_str("\">");
            return ImageMarkup {
                before,
                after: "</span>".into(),
            };
        }
        // Without a source, the browser shows the description.
        let mut before = String::from("<img");
        if let Source::Show(url) = source {
            push_attribute(&mut before, "src", &url);
        }
        if let Some(srcset) = srcset {
            push_attribute(&mut before, "srcset", &srcset);
        }
        before.push_str(" alt=\"");
        ImageMarkup {
            before,
            after: format!("\"{attributes}>"),
        }
    }

    /// Keeps the candidates that may be shown.
    pub(crate) fn shown_srcset(&mut self, value: &str) -> Option<String> {
        self.srcset(value).0
    }

    /// Also returns the first candidate held back.
    fn srcset(&mut self, value: &str) -> (Option<String>, Option<Source>) {
        let mut kept = String::new();
        let mut held_back = None;
        for (url, descriptor) in parse_srcset(value) {
            match self.source(url) {
                Source::Show(url) if !is_data_image(&url) => {
                    if !kept.is_empty() {
                        kept.push_str(", ");
                    }
                    kept.push_str(&url.replace(' ', "%20").replace(',', "%2C"));
                    if !descriptor.is_empty() {
                        kept.push(' ');
                        kept.push_str(descriptor);
                    }
                }
                source @ Source::Blocked(_) => {
                    self.count_blocked();
                    held_back.get_or_insert(source);
                }
                source @ Source::Never(_) => {
                    held_back.get_or_insert(source);
                }
                Source::Show(_) | Source::Drop => {}
            }
        }
        ((!kept.is_empty()).then_some(kept), held_back)
    }

    fn source(&self, url: &str) -> Source {
        let url = strip_ignored(url);
        if is_data_image(&url) {
            return Source::Show(url);
        }
        let web = |web: Option<String>| match web {
            Some(web) if self.allow_remote => Source::Show(web),
            Some(_) => Source::Blocked(url.clone()),
            None => Source::Drop,
        };
        match classify(&url) {
            Target::External(url) => web(web_url(&url)),
            Target::Network(url) => match protocol_relative(&url) {
                Some(url) => web(Some(url)),
                None => Source::Never(url),
            },
            Target::Local { path, .. } => self
                .resolve
                .and_then(|resolve| resolve(&path))
                .map_or(Source::Drop, Source::Show),
            Target::Fragment(_) | Target::Unsupported(_) => Source::Drop,
        }
    }
}

/// `//host/x.png` as a web page means it. The same with a backslash anywhere in
/// front, or with a host that Windows gives a meaning, is a network path.
fn protocol_relative(url: &str) -> Option<String> {
    let rest = url.strip_prefix("//")?;
    rest.starts_with(|c: char| c.is_alphanumeric() || c == '[')
        .then(|| format!("https://{rest}"))
}

fn push_attribute(out: &mut String, name: &str, value: &str) {
    out.push(' ');
    out.push_str(name);
    out.push_str("=\"");
    push_escaped(out, value);
    out.push('"');
}

pub(crate) fn is_data_image(url: &str) -> bool {
    let is_prefix = |text: &str, prefix: &str| {
        text.get(..prefix.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
    };
    const SCHEME: &str = "data:image/";
    is_prefix(url, SCHEME)
        && DATA_TYPES.iter().any(|kind| {
            let rest = &url[SCHEME.len()..];
            is_prefix(rest, kind) && rest[kind.len()..].starts_with([';', ','])
        })
}

/// Splits a `srcset` as the HTML standard does: an address runs up to whitespace,
/// so it may contain commas, but not end in one.
pub(crate) fn parse_srcset(value: &str) -> Vec<(&str, &str)> {
    let is_space = |c: char| c.is_ascii_whitespace();
    let mut candidates = Vec::new();
    let mut rest = value;
    loop {
        rest = rest.trim_start_matches(|c| is_space(c) || c == ',');
        if rest.is_empty() {
            return candidates;
        }
        let (url, after) = rest.split_at(rest.find(is_space).unwrap_or(rest.len()));
        let bare = url.trim_end_matches(',');
        let descriptor = if bare.len() < url.len() {
            rest = after;
            ""
        } else {
            let (descriptor, after) = after.split_at(after.find(',').unwrap_or(after.len()));
            rest = after;
            descriptor.trim_matches(is_space)
        };
        let number = descriptor.strip_suffix(['w', 'x']);
        let valid = number.is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit() || b == b'.'));
        candidates.push((bare, if valid { descriptor } else { "" }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srcset_candidates() {
        assert_eq!(
            parse_srcset(" a.png 1x,b,c.png 2x , d.png 100w, e.png,, f.png (x) ,https://x/y,z"),
            [
                ("a.png", "1x"),
                ("b,c.png", "2x"),
                ("d.png", "100w"),
                ("e.png", ""),
                ("f.png", ""),
                ("https://x/y,z", ""),
            ]
        );
        assert!(parse_srcset(" , ").is_empty());
    }

    #[test]
    fn data_addresses() {
        assert!(is_data_image("data:image/png;base64,AAAA"));
        assert!(is_data_image("DATA:image/SVG+xml,<svg/>"));
        assert!(!is_data_image("data:text/html,x"));
        assert!(!is_data_image("data:image/pngx,x"));
        assert!(!is_data_image("data:image/ü"));
    }

    fn src(url: &str, allow: bool) -> (String, usize) {
        let resolve =
            |path: &str| (path != "gone.png").then(|| format!("mdimg://localhost/{path}"));
        let mut images = Images::new(allow, Some(&resolve));
        let markup = images.markup(Some(url), None, "");
        (
            format!("{}alt{}", markup.before, markup.after),
            images.blocked,
        )
    }

    #[test]
    fn remote_addresses_in_any_spelling_are_held_back() {
        for url in [
            "http://x/y.png",
            "https:/x/y.png",
            r"HTTPS:\\x\y.png",
            "https:x",
            " \u{1}\thttps://x",
            "ht\ntp://x",
            "//x/y.png",
            "/\t/x/y.png",
        ] {
            let (html, blocked) = src(url, false);
            assert!(
                html.starts_with("<span class=\"md-remote-image\""),
                "{html}"
            );
            assert_eq!(blocked, 1, "{url}");
        }
    }

    #[test]
    fn network_paths_never_load() {
        for url in [
            r"\\x\y.png",
            r"/\x/y.png",
            r"\/x/y.png",
            "%2F/x/y.png",
            "%5C%5Cx%5Cy.png",
            "file://x/y.png",
            r"\\?\UNC\x\y.png",
            r"\\.\y",
            "//./pipe/y",
            "//?/UNC/x/y.png",
            "///x/y.png",
        ] {
            for allow in [false, true] {
                let (html, blocked) = src(url, allow);
                assert!(html.starts_with("<span"), "{html}");
                // The reader is offered to load what is counted.
                assert_eq!(blocked, 0, "{url}");
            }
        }
    }

    #[test]
    fn allowed_images() {
        for (url, shown) in [
            (r"HTTPS:\\x/y.png?a&b", "https://x/y.png?a&amp;b"),
            ("//x/y.png", "https://x/y.png"),
            (" /\n/x:8080/y.png", "https://x:8080/y.png"),
            ("a%20b.png", "mdimg://localhost/a b.png"),
            ("data:image/png;base64,AA", "data:image/png;base64,AA"),
        ] {
            assert_eq!(
                src(url, true).0,
                format!("<img src=\"{shown}\" alt=\"alt\">")
            );
        }
        for url in [
            "gone.png",
            "javascript:x",
            "data:text/html,x",
            "",
            "#x",
            "mailto:x",
        ] {
            assert_eq!(src(url, true).0, "<img alt=\"alt\">", "{url}");
        }
    }

    #[test]
    fn one_image_counts_once() {
        let resolve = |path: &str| Some(path.to_owned());
        let mut images = Images::new(false, Some(&resolve));
        let html = images.markup(Some("a.png"), Some("https://x 1x, b.png 2x, //y 3x"), "");
        assert_eq!(html.before, "<img src=\"a.png\" srcset=\"b.png 2x\" alt=\"");
        assert_eq!(images.blocked, 1);

        images.enter_picture();
        images.srcset("https://x/dark.png");
        images.markup(Some("https://x/light.png"), None, "");
        images.leave_picture();
        assert_eq!(images.blocked, 2);

        let only_set = images.markup(None, Some("https://x 1x"), "");
        assert!(only_set.before.starts_with("<span"));
        assert_eq!(images.blocked, 3);
    }
}
