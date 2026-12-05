//! The system's dialog that loads or saves a preset file, or picks a file for the plugin to load,
//! e.g. a sample, after AudioRef's.
//!
//! The dialog must not hold up the host. On Windows and Linux it runs on a thread of its own,
//! which also reads or writes the file, or loads the file picked, and hands the outcome to the
//! window through a mutex the window looks at in each frame; the window's thread goes on drawing.
//! The thread is joined when the window is freed, so it never outlives the library: if the dialog
//! is still open then, the host waits until it is closed.
//!
//! On macOS the system shows dialogs only from the main thread, which the window runs on: there
//! the dialog is modal, as usual on macOS. It must not run inside a frame, though: baseview holds
//! the window's handler while egui draws, and the modal loop of the dialog hands the window
//! events, which baseview can't give the handler then, and the host would crash. So the frame
//! only queues the dialog on the main queue (Grand Central Dispatch), and it runs once the frame
//! is over, as the main thread's next task.

use std::io::Read as _;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
#[cfg(not(target_os = "macos"))]
use std::thread::{self, JoinHandle};

use cody_model::i18n::{Lang, Message, Named, Window};
use cody_model::preset::{EXTENSION, MAX_BYTES};

/// What a dialog ended with, for the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The text of a preset file that was read, to parse.
    Loaded(String),
    /// A preset file was written.
    Saved,
    /// Reading or writing failed.
    Failed(Message),
}

/// Where the dialog stands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum Status {
    /// Closed, with nothing for the window.
    #[default]
    Closed,
    /// Open.
    Open,
    /// Closed with an outcome, until the window takes it.
    Done(Outcome),
}

/// Locks a mutex, also one that a thread left poisoned: the status is a plain value, which a
/// panic can't leave half written.
fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The dialog of the window, at most one at a time.
#[derive(Default)]
pub struct Dialog {
    /// Where it stands, shared with its thread.
    status: Arc<Mutex<Status>>,
    /// The thread of the last dialog.
    #[cfg(not(target_os = "macos"))]
    thread: Mutex<Option<JoinHandle<()>>>,
}

/// Reads a preset file, at most [`MAX_BYTES`] of it.
fn read(path: &Path) -> Outcome {
    let Ok(file) = std::fs::File::open(path) else {
        return Outcome::Failed(Message::ReadFailed);
    };
    let mut text = String::new();
    let limit = u64::try_from(MAX_BYTES).unwrap_or(u64::MAX) + 1;
    match file.take(limit).read_to_string(&mut text) {
        Ok(_) if text.len() > MAX_BYTES => Outcome::Failed(Message::TooLarge),
        Ok(_) => Outcome::Loaded(text),
        Err(_) => Outcome::Failed(Message::ReadFailed),
    }
}

/// Writes a preset file, with the extension of preset files if it has none.
fn write(path: &Path, json: &str) -> Outcome {
    let path = if path.extension().is_none() {
        path.with_extension(EXTENSION)
    } else {
        path.to_path_buf()
    };
    match std::fs::write(path, json) {
        Ok(()) => Outcome::Saved,
        Err(_) => Outcome::Failed(Message::WriteFailed),
    }
}

impl Dialog {
    /// Whether a dialog is open: then the window opens no other.
    #[must_use]
    pub fn is_open(&self) -> bool {
        *lock(&self.status) == Status::Open
    }

    /// What the last dialog ended with, once.
    #[must_use]
    pub fn take(&self) -> Option<Outcome> {
        let mut status = lock(&self.status);
        match std::mem::take(&mut *status) {
            Status::Done(outcome) => Some(outcome),
            other => {
                *status = other;
                None
            }
        }
    }

    /// The system's dialog, with the filter of a plugin's preset files.
    fn dialog(lang: Lang, plugin: &str, title: Window) -> rfd::FileDialog {
        rfd::FileDialog::new()
            .set_title(title.get(lang))
            .add_filter(Named::PresetFiles.get(lang, plugin), &[EXTENSION])
    }

    /// Opens the dialog that loads a preset file of a plugin, unless one is open already.
    pub fn load(&self, lang: Lang, plugin: &str) {
        let dialog = Self::dialog(lang, plugin, Window::LoadPreset);
        self.run(move || dialog.pick_file().map(|path| read(&path)));
    }

    /// Opens the dialog that saves a preset of a plugin, as its JSON, to a file, unless one is
    /// open already.
    pub fn save(&self, lang: Lang, plugin: &str, name: &str, json: String) {
        let dialog = Self::dialog(lang, plugin, Window::SavePreset)
            .set_file_name(format!("{name}.{EXTENSION}"));
        self.run(move || dialog.save_file().map(|path| write(&path, &json)));
    }

    /// Opens the dialog that picks a file for the plugin to load, with a title and a filter of
    /// the extensions it reads, unless one is open already, and hands the file to `load` where
    /// the dialog runs: on its thread on Windows and Linux, so the window goes on drawing while
    /// the file loads. The plugin shows what it loaded itself: the dialog has no outcome then.
    pub fn pick(
        &self,
        title: &str,
        filter: &str,
        extensions: &[&str],
        load: impl FnOnce(&Path) + Send + 'static,
    ) {
        let dialog = rfd::FileDialog::new()
            .set_title(title)
            .add_filter(filter, extensions);
        self.run(move || {
            if let Some(path) = dialog.pick_file() {
                load(&path);
            }
            None
        });
    }

    /// Runs a dialog and what it does with the file, unless a dialog is open already.
    fn run(&self, dialog: impl FnOnce() -> Option<Outcome> + Send + 'static) {
        {
            let mut status = lock(&self.status);
            if *status == Status::Open {
                return;
            }
            *status = Status::Open;
        }
        #[cfg(target_os = "macos")]
        {
            let status = self.status.clone();
            on_main_queue(move || finish(&status, dialog()));
        }
        #[cfg(not(target_os = "macos"))]
        {
            let mut thread = lock(&self.thread);
            // The last dialog was closed, so its thread is done or about to be.
            if let Some(last) = thread.take() {
                drop(last.join());
            }
            let status = self.status.clone();
            let spawned = thread::Builder::new()
                .name(String::from("cody-file-dialog"))
                .spawn(move || finish(&status, dialog()));
            match spawned {
                Ok(handle) => *thread = Some(handle),
                // Without a thread, no dialog.
                Err(_) => *lock(&self.status) = Status::Closed,
            }
        }
    }
}

/// Runs a dialog on the main thread once the frame that opens it is over, outside baseview's
/// handler.
#[cfg(all(target_os = "macos", not(test)))]
fn on_main_queue(dialog: impl FnOnce() + Send + 'static) {
    dispatch2::DispatchQueue::main().exec_async(dialog);
}

/// In the tests, the main thread doesn't run the main queue, which would leave the dialog waiting
/// for good: it runs at once.
#[cfg(all(target_os = "macos", test))]
fn on_main_queue(dialog: impl FnOnce() + Send + 'static) {
    dialog();
}

/// Notes what a dialog ended with; nothing if it was cancelled.
fn finish(status: &Mutex<Status>, outcome: Option<Outcome>) {
    *lock(status) = outcome.map_or(Status::Closed, Status::Done);
}

#[cfg(not(target_os = "macos"))]
impl Drop for Dialog {
    fn drop(&mut self) {
        if let Some(thread) = lock(&self.thread).take() {
            drop(thread.join());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use cody_model::i18n::Message;
    use cody_model::preset::MAX_BYTES;

    use super::{Dialog, Outcome, read, write};

    fn folder() -> PathBuf {
        let folder = std::env::temp_dir().join(format!("cody-gui-browse-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn files_are_written_and_read_back() {
        let path = folder().join("preset");
        assert_eq!(write(&path, "{}"), Outcome::Saved);
        // Without an extension, the file gets that of presets.
        assert_eq!(
            read(&path.with_extension("json")),
            Outcome::Loaded(String::from("{}"))
        );
        assert_eq!(
            read(&folder().join("missing.json")),
            Outcome::Failed(Message::ReadFailed)
        );
        let large = folder().join("large.json");
        std::fs::write(&large, "x".repeat(MAX_BYTES + 1)).unwrap();
        assert_eq!(read(&large), Outcome::Failed(Message::TooLarge));
        assert_eq!(
            write(&folder().join("no/such/folder/p.json"), "{}"),
            Outcome::Failed(Message::WriteFailed)
        );
    }

    #[test]
    fn hands_over_the_outcome_once() {
        let dialog = Dialog::default();
        assert!(!dialog.is_open());
        assert_eq!(dialog.take(), None);
        dialog.run(|| Some(Outcome::Saved));
        let outcome = loop {
            if let Some(outcome) = dialog.take() {
                break outcome;
            }
            std::thread::yield_now();
        };
        assert_eq!(outcome, Outcome::Saved);
        // A cancelled dialog hands over nothing.
        dialog.run(|| None);
        while dialog.is_open() {
            std::thread::yield_now();
        }
        assert_eq!(dialog.take(), None);
    }
}
