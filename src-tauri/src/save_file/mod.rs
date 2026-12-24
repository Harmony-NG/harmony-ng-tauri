//! Saves a file of the web app, such as a backup, where the user chooses in the system's dialog.
//! The page (`src/save-file.ts`) gives a name, then the content part by part: it is told neither
//! the place nor of any other file, and nothing is kept elsewhere, as a backup holds secrets.

#[cfg(target_os = "android")]
mod android;
#[cfg(desktop)]
mod desktop;

use std::fs::File;
use std::io::{self, ErrorKind, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use base64::prelude::{Engine, BASE64_STANDARD};
use serde::Serialize;
use tauri::{State, WebviewWindow};

#[cfg(target_os = "android")]
use android as system;
#[cfg(desktop)]
use desktop as system;

pub use system::plugin;

/// Why a file is not saved. The page has a message for each (`src/save-file.ts`).
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SaveError {
    Full,
    Refused,
    Failed,
}

impl From<io::Error> for SaveError {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Self::Full,
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => Self::Refused,
            _ => Self::Failed,
        }
    }
}

type Close = dyn FnOnce(bool) -> io::Result<()> + Send;

/// A file being written. Dropped before [`NewFile::finish`], it is removed: half a backup is of no
/// use, and holds secrets all the same.
struct NewFile {
    file: File,
    /// Told whether to keep the file.
    close: Option<Box<Close>>,
}

impl NewFile {
    fn new(file: File, close: impl FnOnce(bool) -> io::Result<()> + Send + 'static) -> Self {
        Self {
            file,
            close: Some(Box::new(close)),
        }
    }

    fn finish(mut self) -> io::Result<()> {
        // Some systems only say here that the disk is full, and some places cannot say.
        match self.file.sync_all() {
            Err(error)
                if !matches!(
                    error.kind(),
                    ErrorKind::InvalidInput | ErrorKind::Unsupported
                ) =>
            {
                return Err(error);
            }
            _ => {}
        }
        self.close.take().map_or(Ok(()), |close| close(true))
    }
}

impl Drop for NewFile {
    fn drop(&mut self) {
        if let Some(close) = self.close.take() {
            // Emptied first: Android may refuse to remove it.
            let _ = self.file.set_len(0);
            let _ = close(false);
        }
    }
}

/// The one file being saved, if any.
#[derive(Default)]
pub struct Saving {
    current: Mutex<Option<NewFile>>,
    /// How many times a page gave up: a dialog it left open then answers for nothing.
    aborts: AtomicUsize,
}

impl Saving {
    fn current(&self) -> MutexGuard<'_, Option<NewFile>> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps the file the user chose, unless the page that asked gave up since `aborts`.
    fn start(&self, new: NewFile, aborts: usize) -> bool {
        let mut current = self.current();
        let wanted = self.aborts.load(Ordering::Relaxed) == aborts;
        if wanted {
            *current = Some(new);
        }
        wanted
    }

    fn abort(&self) {
        let mut current = self.current();
        self.aborts.fetch_add(1, Ordering::Relaxed);
        *current = None;
    }

    fn write(&self, content: &[u8]) -> Result<(), SaveError> {
        let mut current = self.current();
        let new = current.as_mut().ok_or(SaveError::Failed)?;
        let written = new.file.write_all(content);
        if written.is_err() {
            *current = None;
        }
        Ok(written?)
    }

    fn finish(&self) -> Result<(), SaveError> {
        let new = self.current().take().ok_or(SaveError::Failed)?;
        Ok(new.finish()?)
    }
}

/// Asks the user where to save a file: `false` when they cancel.
#[tauri::command]
pub async fn save_file_open(
    window: WebviewWindow,
    saving: State<'_, Saving>,
    name: String,
) -> Result<bool, SaveError> {
    let aborts = saving.aborts.load(Ordering::Relaxed);
    let new = system::choose(window, name).await?;
    Ok(new.is_some_and(|new| saving.start(new, aborts)))
}

/// Adds a part of the content, in base64.
#[tauri::command(async)]
pub fn save_file_write(saving: State<'_, Saving>, content: &str) -> Result<(), SaveError> {
    let content = BASE64_STANDARD
        .decode(content)
        .map_err(|_| SaveError::Failed)?;
    saving.write(&content)
}

#[tauri::command(async)]
pub fn save_file_finish(saving: State<'_, Saving>) -> Result<(), SaveError> {
    saving.finish()
}

/// Gives up the file being saved: called by each page as it loads, for the one before.
#[tauri::command(async)]
pub fn save_file_abort(saving: State<'_, Saving>) {
    saving.abort();
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    /// A file being saved under a name of its own, and its path. Closed to be kept, it is renamed.
    fn saving(name: &str, open: fn(&PathBuf) -> io::Result<File>) -> (Saving, PathBuf) {
        let path = std::env::temp_dir().join(format!("harmony-ng-{}-{name}", std::process::id()));
        fs::write(&path, "before").unwrap();
        let closed = path.clone();
        let new = NewFile::new(open(&path).unwrap(), move |keep| {
            if keep {
                fs::rename(&closed, closed.with_extension("kept"))
            } else {
                fs::remove_file(closed)
            }
        });
        let saving = Saving::default();
        assert!(saving.start(new, 0));
        (saving, path)
    }

    #[test]
    fn a_finished_file_holds_every_part_and_nothing_else() {
        let (saving, path) = saving("finished", |path| File::create(path));
        saving.write(b"half ").unwrap();
        saving.write(b"and half").unwrap();
        saving.finish().unwrap();
        assert_eq!(saving.write(b"late"), Err(SaveError::Failed));
        let kept = path.with_extension("kept");
        assert_eq!(fs::read(&kept).unwrap(), b"half and half");
        fs::remove_file(kept).unwrap();
    }

    #[test]
    fn a_file_given_up_is_removed() {
        let (saving, path) = saving("given-up", |path| File::create(path));
        saving.write(b"half").unwrap();
        saving.abort();
        assert!(!path.exists());
        assert_eq!(saving.finish(), Err(SaveError::Failed));
    }

    #[test]
    fn a_file_chosen_after_the_page_gave_up_is_removed() {
        let (saving, path) = saving("late", |path| File::create(path));
        let late = saving.current().take().unwrap();
        saving.abort();
        assert!(!saving.start(late, 0));
        assert!(!path.exists());
        assert_eq!(saving.finish(), Err(SaveError::Failed));
    }

    #[test]
    fn a_file_that_cannot_be_written_is_removed() {
        // Open for reading only: every write fails.
        let (saving, path) = saving("unwritable", |path| File::open(path));
        assert!(saving.write(b"content").is_err());
        assert!(!path.exists());
    }

    #[test]
    fn the_page_is_told_a_full_disk_and_a_refusal_apart() {
        for (kind, told) in [
            (ErrorKind::StorageFull, "\"full\""),
            (ErrorKind::QuotaExceeded, "\"full\""),
            (ErrorKind::PermissionDenied, "\"refused\""),
            (ErrorKind::ReadOnlyFilesystem, "\"refused\""),
            (ErrorKind::BrokenPipe, "\"failed\""),
        ] {
            let error = SaveError::from(io::Error::from(kind));
            assert_eq!(serde_json::to_string(&error).unwrap(), told);
        }
    }
}
