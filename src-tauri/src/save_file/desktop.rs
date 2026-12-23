use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use rfd::AsyncFileDialog;
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, WebviewWindow, Wry};
use tokio::sync::oneshot;

use super::{NewFile, SaveError, Saving};

pub fn plugin() -> TauriPlugin<Wry> {
    Builder::new("save-file")
        .setup(|app, _| {
            app.manage(Saving::default());
            Ok(())
        })
        .build()
}

/// The system's save dialog, which also asks before it replaces a file.
pub async fn choose(window: WebviewWindow, name: String) -> Result<Option<NewFile>, SaveError> {
    let (shown, dialog) = oneshot::channel();
    let parent = window.clone();
    // macOS opens a dialog from the main thread only.
    window
        .run_on_main_thread(move || {
            let dialog = AsyncFileDialog::new()
                .set_parent(&parent)
                .set_file_name(name);
            let _ = shown.send(dialog.save_file());
        })
        .map_err(|_| SaveError::Failed)?;
    let Some(chosen) = dialog.await.map_err(|_| SaveError::Failed)?.await else {
        return Ok(None);
    };
    Ok(Some(replace(chosen.path())?))
}

/// Writes next to the file, which is only replaced once the new one is whole: until then, an
/// earlier backup stays as it was.
fn replace(path: &Path) -> io::Result<NewFile> {
    // The file itself, not a link to it.
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let folder = path.parent().ok_or(ErrorKind::InvalidInput)?;
    let (file, temporary) = tempfile::Builder::new()
        .prefix(".harmony-ng-")
        .tempfile_in(folder)?
        .into_parts();
    Ok(NewFile::new(file, move |keep| {
        if keep {
            temporary.persist(path)?;
        }
        // Otherwise removed as it is dropped.
        Ok(())
    }))
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn a_file_is_only_replaced_by_a_whole_one() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("backup.json");
        fs::write(&path, "before").unwrap();

        let mut given_up = replace(&path).unwrap();
        given_up.file.write_all(b"half").unwrap();
        drop(given_up);
        assert_eq!(fs::read(&path).unwrap(), b"before");

        let mut whole = replace(&path).unwrap();
        whole.file.write_all(b"after").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"before");
        whole.finish().unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"after");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
    }
}
