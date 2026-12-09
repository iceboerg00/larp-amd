//! Lines for a test run's log file, written by a thread of the host's own.
//!
//! The title's threads (the UI's included) may not open files themselves (the
//! file layer answers them), so `note` only queues the line; the writer thread,
//! started from the host's main thread before the title runs, appends it.

use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::{Sender, channel};

static SENDER: Mutex<Option<Sender<(&'static str, String)>>> = Mutex::new(None);

/// Starts the writer: files go in `dir`. Call it once, from the host's thread.
pub fn start(dir: PathBuf) {
    let (tx, rx) = channel::<(&'static str, String)>();
    if std::thread::Builder::new()
        .name("larp-hostlog".into())
        .spawn(move || {
            for (file, line) in rx {
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(file)) {
                    let _ = writeln!(f, "{line}");
                }
            }
        })
        .is_ok()
    {
        *SENDER.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
    }
}

/// Queues `line` for `file` (in the directory given to [`start`]).
pub fn note(file: &'static str, line: String) {
    if let Some(tx) = SENDER.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        let _ = tx.send((file, line));
    }
}
