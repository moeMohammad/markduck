//! The small part of freedesktop's desktop entries that MarkDuck reads and writes.

use std::{ffi::OsString, path::Path};

#[derive(Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub terminal: bool,
    /// As written in the file, after undoing the general escapes.
    exec: String,
}

impl Entry {
    /// `None` when this is not something that can be started.
    pub fn parse(text: &str) -> Option<Self> {
        let mut inside = false;
        let (mut name, mut exec, mut terminal) = (None, None, false);
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                inside = line == "[Desktop Entry]";
                continue;
            }
            let Some((key, value)) = line.split_once('=').filter(|_| inside) else {
                continue;
            };
            let value = value.trim_start();
            match key.trim_end() {
                "Name" => name = Some(unescape(value)),
                "Exec" => exec = Some(unescape(value)),
                "Terminal" => terminal = value == "true",
                _ => {}
            }
        }
        Some(Self {
            name: name?,
            exec: exec?,
            terminal,
        })
    }

    /// The program and its arguments, with `file` where the entry wants it.
    pub fn command(&self, file: &Path) -> Option<Vec<OsString>> {
        let mut command = Vec::new();
        let mut placed = false;
        for word in split(&self.exec)? {
            match word.as_str() {
                "%f" | "%F" | "%u" | "%U" => {
                    if !placed {
                        // A plain path is valid for all four, and the only form
                        // that every program understands.
                        command.push(file.into());
                        placed = true;
                    }
                }
                "%i" => {}
                _ => {
                    // The file can also be a part of a word, as in `--file=%f`.
                    let mut out = OsString::new();
                    let mut chars = word.chars();
                    while let Some(c) = chars.next() {
                        if c != '%' {
                            out.push(c.encode_utf8(&mut [0; 4]));
                            continue;
                        }
                        match chars.next() {
                            Some('%') => out.push("%"),
                            Some('f' | 'F' | 'u' | 'U') => {
                                out.push(file);
                                placed = true;
                            }
                            Some('c') => out.push(&self.name),
                            _ => {}
                        }
                    }
                    if !out.is_empty() {
                        command.push(out);
                    }
                }
            }
        }
        if command.is_empty() {
            return None;
        }
        if !placed {
            command.push(file.into());
        }
        Some(command)
    }
}

/// The escapes that apply to every text value.
fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(other) => out.extend(['\\', other]),
            None => out.push('\\'),
        }
    }
    out
}

/// Splits `Exec` into words. `None` if a quote is never closed.
fn split(exec: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' | '\n' => words.extend(word.take()),
            '"' => {
                let word = word.get_or_insert_default();
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => word.push(chars.next()?),
                        c => word.push(c),
                    }
                }
            }
            '\\' => word.get_or_insert_default().extend(chars.next()),
            c => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    Some(words)
}

/// `path` as one word of an `Exec` line. `None` for names that it cannot express.
#[cfg(any(target_os = "linux", test))]
pub fn quote(path: &str) -> Option<String> {
    if path.contains(['\n', '\r']) {
        return None;
    }
    let mut out = String::from("\"");
    for c in path.chars() {
        match c {
            // Escaped once for the quotes, and that backslash once more as text.
            '"' | '`' | '$' => out.extend(['\\', '\\', c]),
            '\\' => out.push_str("\\\\\\\\"),
            '%' => out.push_str("%%"),
            c => out.push(c),
        }
    }
    out.push('"');
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(exec: &str) -> Option<Vec<String>> {
        let entry = Entry::parse(&format!("[Desktop Entry]\nName=App\nExec={exec}\n"))?;
        let command = entry.command(Path::new("/x/a b.md"))?;
        Some(
            command
                .into_iter()
                .map(|word| word.into_string().unwrap())
                .collect(),
        )
    }

    #[test]
    fn places_the_file() {
        for code in ["%f", "%F", "%u", "%U"] {
            assert_eq!(
                command(&format!("kate -b {code}")).unwrap(),
                ["kate", "-b", "/x/a b.md"]
            );
        }
        assert_eq!(command("gedit").unwrap(), ["gedit", "/x/a b.md"]);
        assert_eq!(
            command("app --file=%f --x").unwrap(),
            ["app", "--file=/x/a b.md", "--x"]
        );
    }

    #[test]
    fn drops_the_other_codes() {
        assert_eq!(
            command("app %i --caption %c %k %U").unwrap(),
            ["app", "--caption", "App", "/x/a b.md"]
        );
        assert_eq!(command("app 100%% %f").unwrap()[1], "100%");
    }

    #[test]
    fn understands_quotes() {
        assert_eq!(
            command(r#""/opt/My App/run" "a \\"b\\" \\$c" %f"#).unwrap(),
            ["/opt/My App/run", r#"a "b" $c"#, "/x/a b.md"]
        );
        assert_eq!(command("env A=\"\" app %f").unwrap()[1], "A=");
        assert_eq!(command(r#""open"#), None);
        assert_eq!(command(""), None);
    }

    #[test]
    fn reads_only_the_main_group() {
        let entry = Entry::parse(
            "# comment\n[Desktop Entry]\nName=Vim\nName[de]=Wim\nExec = vim %F\nTerminal=true\n\
             [Desktop Action new]\nName=New\nExec=other\n",
        )
        .unwrap();
        assert_eq!(entry.name, "Vim");
        assert!(entry.terminal);
        assert_eq!(entry.exec, "vim %F");
        assert_eq!(Entry::parse("[Desktop Entry]\nName=Link\nType=Link"), None);
        assert_eq!(Entry::parse("not a desktop file"), None);
    }

    #[test]
    fn quoting_survives_the_round_trip() {
        for path in [
            "/home/me/MarkDuck.AppImage",
            r#"/a b/100% "$HOME" `x` \ '.AppImage"#,
        ] {
            assert_eq!(command(&quote(path).unwrap()).unwrap()[0], path);
        }
        assert_eq!(quote("/a\nb"), None);
    }
}
