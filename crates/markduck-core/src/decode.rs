//! Bytes from disk → text with `\n` line endings.

use std::borrow::Cow;

use encoding_rs::{Encoding, UTF_8, WINDOWS_1252};

const LEGACY: &str = "This file is not valid UTF-8, so some characters may be wrong.";
const DAMAGED: &str = "Some characters in this file are damaged and could not be shown.";

pub(crate) fn decode(bytes: &[u8]) -> (Cow<'_, str>, Option<&'static str>) {
    let (text, notice) = match Encoding::for_bom(bytes) {
        Some((encoding, bom)) => {
            let (text, damaged) = encoding.decode_without_bom_handling(&bytes[bom..]);
            (text, damaged.then_some(DAMAGED))
        }
        None => match std::str::from_utf8(bytes) {
            Ok(text) => (Cow::Borrowed(text), None),
            Err(_) if mostly_utf8(bytes) => {
                (UTF_8.decode_without_bom_handling(bytes).0, Some(DAMAGED))
            }
            // The likeliest single-byte encoding, and one that accepts any byte.
            Err(_) => (
                WINDOWS_1252.decode_without_bom_handling(bytes).0,
                Some(LEGACY),
            ),
        },
    };
    (unix_line_endings(text), notice)
}

/// A UTF-8 file with a few broken bytes has more good multi-byte characters than
/// bad ones; in other encodings such sequences hardly ever come about by chance.
fn mostly_utf8(bytes: &[u8]) -> bool {
    let (mut good, mut bad) = (0usize, 0usize);
    for chunk in bytes.utf8_chunks() {
        good += chunk.valid().chars().filter(|c| !c.is_ascii()).count();
        bad += usize::from(!chunk.invalid().is_empty());
    }
    good > bad
}

/// The parser counts all three kinds of line ending alike, so source positions
/// do not change.
fn unix_line_endings(text: Cow<'_, str>) -> Cow<'_, str> {
    if text.contains('\r') {
        Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn check(bytes: &[u8], text: &str, notice: Option<&str>) {
        let (actual, actual_notice) = decode(bytes);
        assert_eq!((&*actual, actual_notice), (text, notice));
    }

    #[test]
    fn unicode() {
        check("grün 🦆".as_bytes(), "grün 🦆", None);
        check(b"\xEF\xBB\xBFa", "a", None);
        check(b"\xFF\xFEa\0\xFC\0", "aü", None);
        check(b"\xFE\xFF\0a\0\xFC", "aü", None);
        check(b"", "", None);
    }

    #[test]
    fn damaged() {
        check(b"\xFF\xFEa\0\xFC", "a\u{FFFD}", Some(DAMAGED));
        check("üöä\u{0}".as_bytes(), "üöä\0", None);
        check(b"\xC3\xBC\xC3\xB6 \xFF.", "üö \u{FFFD}.", Some(DAMAGED));
    }

    #[test]
    fn single_byte() {
        check(b"na\xEFve \x93x\x94", "naïve “x”", Some(LEGACY));
    }

    #[test]
    fn line_endings() {
        check(b"a\r\nb\rc\n", "a\nb\nc\n", None);
    }
}
