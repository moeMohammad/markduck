//! The command line, for this process and for launches forwarded by another one.

use std::ffi::OsString;

pub const HELP: &str = "\
MarkDuck opens Markdown files and makes them pleasant to read.

Usage: markduck [FILE]...

Options:
  -h, --help     Show this help
  -V, --version  Show the version
";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Run(Launch),
    Help,
    Version,
    Invalid(String),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Launch {
    pub files: Vec<OsString>,
    /// Set by `forward`, never by a person: lets the running window take the
    /// focus that the launcher granted to the second process.
    pub activation_token: Option<String>,
    /// Set by `forward`: when the second process started, in Unix milliseconds.
    pub started: Option<u64>,
}

pub const TOKEN_OPTION: &str = "--markduck-activation=";
pub const STARTED_OPTION: &str = "--markduck-started=";

/// `args` without the program name.
pub fn parse(args: impl IntoIterator<Item = OsString>) -> Command {
    let mut launch = Launch::default();
    let mut only_files = false;
    for arg in args {
        let text = arg.to_string_lossy();
        if only_files || !text.starts_with('-') || text == "-" {
            // Shells and launchers can pass an empty argument for an unset variable.
            if !arg.is_empty() {
                launch.files.push(arg);
            }
            continue;
        }
        match &*text {
            "--" => only_files = true,
            "-h" | "--help" => return Command::Help,
            "-V" | "--version" => return Command::Version,
            // Finder adds this process number on some macOS versions.
            _ if cfg!(target_os = "macos") && text.starts_with("-psn_") => {}
            _ => {
                if let Some(token) = text.strip_prefix(TOKEN_OPTION) {
                    launch.activation_token = Some(token.to_owned());
                } else if let Some(started) = text.strip_prefix(STARTED_OPTION) {
                    launch.started = started.parse().ok();
                } else {
                    return Command::Invalid(text.into_owned());
                }
            }
        }
    }
    Command::Run(launch)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Command {
        parse(args.iter().map(OsString::from))
    }

    fn files(names: &[&str]) -> Command {
        Command::Run(Launch {
            files: names.iter().map(OsString::from).collect(),
            ..Launch::default()
        })
    }

    #[test]
    fn collects_files() {
        assert_eq!(run(&[]), files(&[]));
        assert_eq!(run(&["a.md", "b c.md"]), files(&["a.md", "b c.md"]));
        assert_eq!(run(&["", "a.md"]), files(&["a.md"]));
        assert_eq!(run(&["-"]), files(&["-"]));
    }

    #[test]
    fn answers_options_anywhere() {
        assert_eq!(run(&["a.md", "--version"]), Command::Version);
        assert_eq!(run(&["-V"]), Command::Version);
        assert_eq!(run(&["--help", "--nonsense"]), Command::Help);
        assert_eq!(run(&["-h"]), Command::Help);
    }

    #[test]
    fn rejects_unknown_options() {
        assert_eq!(run(&["--fast"]), Command::Invalid("--fast".into()));
        assert_eq!(run(&["a.md", "-x"]), Command::Invalid("-x".into()));
    }

    #[test]
    fn double_dash_ends_options() {
        assert_eq!(run(&["--", "--help", "-x.md"]), files(&["--help", "-x.md"]));
    }

    #[test]
    fn reads_what_forward_adds() {
        assert_eq!(
            run(&[
                "--markduck-activation=kwin-1",
                "--markduck-started=12",
                "--",
                "-a.md"
            ]),
            Command::Run(Launch {
                files: vec!["-a.md".into()],
                activation_token: Some("kwin-1".into()),
                started: Some(12),
            })
        );
    }
}
