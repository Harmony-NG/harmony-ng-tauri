use std::fs::{self, File};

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
    let path = chosen.path().to_owned();
    let file = File::create(&path)?;
    Ok(Some(NewFile::new(file, move |keep| {
        if !keep {
            let _ = fs::remove_file(path);
        }
    })))
}
