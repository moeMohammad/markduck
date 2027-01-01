#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
#[cfg(target_os = "linux")]
mod appimage;
mod children;
mod cli;
mod desktop_entry;
mod documents;
mod editor;
#[cfg(target_os = "linux")]
mod forward;
mod images;
mod ipc;
mod links;
#[cfg(any(target_os = "macos", test))]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod menu;
mod paths;
mod store;
mod timing;
mod updates;
mod watcher;
mod window;

use std::{io::Write, process::ExitCode};

fn main() -> ExitCode {
    #[cfg(windows)]
    attach_console();
    timing::init();

    let launch = match cli::parse(std::env::args_os().skip(1)) {
        cli::Command::Run(launch) => launch,
        cli::Command::Help => return answer(cli::HELP),
        cli::Command::Version => {
            return answer(concat!("markduck ", env!("CARGO_PKG_VERSION"), "\n"))
        }
        cli::Command::Invalid(option) => {
            let _ = writeln!(
                std::io::stderr(),
                "markduck: unknown option “{option}”\nTry “markduck --help”."
            );
            return ExitCode::from(2);
        }
    };

    #[cfg(target_os = "linux")]
    let cwd = forward::caller_folder();
    #[cfg(not(target_os = "linux"))]
    let cwd = std::env::current_dir().unwrap_or_default();

    #[cfg(target_os = "linux")]
    if forward::to_running_instance(&launch.files, &cwd) {
        return ExitCode::SUCCESS;
    }

    let documents = documents::Documents::new();
    documents.open(documents::Request {
        paths: app::paths_of(&launch, &cwd),
        activate: true,
        fragment: None,
    });
    timing::mark("args");

    match app::run(documents) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "markduck: could not start: {error}");
            ExitCode::FAILURE
        }
    }
}

fn answer(text: &str) -> ExitCode {
    // Not `print!`, which panics when the reader is gone, as with `| head`.
    let mut out = std::io::stdout();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

/// A windowed program has no console of its own, so what it prints would vanish.
#[cfg(windows)]
fn attach_console() {
    use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    // Fails when started from Explorer, where there is nobody to read it either.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}
