//! `MARKDUCK_TIMING=1` prints how long each startup step took; any other value
//! names a file to append to, for places where stderr cannot be read.

use std::{
    fs::File,
    io::Write,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

struct Timing {
    /// Time the process had already existed when `init` ran.
    before: Duration,
    since: Instant,
    /// `None` writes to stderr.
    file: Option<Mutex<File>>,
}

static TIMING: OnceLock<Timing> = OnceLock::new();

pub fn init() {
    let Some(value) = std::env::var_os("MARKDUCK_TIMING").filter(|v| !v.is_empty() && v != "0")
    else {
        return;
    };
    let file = if value == "1" {
        None
    } else {
        let mut options = File::options();
        match options.create(true).append(true).open(&value) {
            Ok(file) => Some(Mutex::new(file)),
            Err(_) => return,
        }
    };
    let _ = TIMING.set(Timing {
        before: process_age().unwrap_or_default(),
        since: Instant::now(),
        file,
    });
}

pub fn mark(step: &str) {
    if let Some(timing) = TIMING.get() {
        write(timing, step, timing.before + timing.since.elapsed());
    }
}

/// For a launch that was handed to this process: `started` is when that launch began.
pub fn mark_since(step: &str, started: u64) {
    if let Some(timing) = TIMING.get() {
        write(
            timing,
            step,
            Duration::from_millis(unix_ms().saturating_sub(started)),
        );
    }
}

fn write(timing: &Timing, step: &str, elapsed: Duration) {
    // One write per line, so that several processes can share a file.
    let line = format!("markduck-timing {step} {}\n", elapsed.as_millis());
    let _ = match &timing.file {
        Some(file) => file
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .write_all(line.as_bytes()),
        None => std::io::stderr().write_all(line.as_bytes()),
    };
}

/// When this process started, in Unix milliseconds.
#[cfg(target_os = "linux")]
pub fn started_unix_ms() -> u64 {
    unix_ms().saturating_sub(process_age().unwrap_or_default().as_millis() as u64)
}

pub fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// Loading WebKitGTK and its libraries takes a while before `main` runs, which
/// a clock started in `main` would hide. Accurate to 10 ms.
#[cfg(target_os = "linux")]
fn process_age() -> Option<Duration> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    let uptime = std::fs::read_to_string("/proc/uptime").ok()?;
    // The process name is in parentheses and may contain spaces itself.
    let started: f64 = stat
        .rsplit_once(')')?
        .1
        .split_whitespace()
        .nth(19)?
        .parse()
        .ok()?;
    let uptime: f64 = uptime.split_whitespace().next()?.parse().ok()?;
    // The kernel reports these ticks at a fixed 100 per second to user space.
    Duration::try_from_secs_f64(uptime - started / 100.0).ok()
}

#[cfg(not(target_os = "linux"))]
fn process_age() -> Option<Duration> {
    None
}
