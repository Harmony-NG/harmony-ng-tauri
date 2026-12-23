//! The Kotlin side is SaveFilePlugin.kt, in gen/android.

use std::fs::File;
use std::os::fd::{FromRawFd, OwnedFd, RawFd};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
use tauri::{Manager, WebviewWindow, Wry};

use super::{NewFile, SaveError, Saving};

struct Documents(PluginHandle<Wry>);

/// The document the user made, open for writing: this side has to close it.
#[derive(Deserialize)]
struct Document {
    uri: String,
    fd: RawFd,
}

#[derive(Serialize)]
struct Create {
    name: String,
}

#[derive(Serialize)]
struct Close {
    uri: String,
    keep: bool,
}

pub fn plugin() -> TauriPlugin<Wry> {
    Builder::new("save-file")
        .setup(|app, api| {
            let handle = api.register_android_plugin("com.harmony.hubcontrol", "SaveFilePlugin")?;
            app.manage(Documents(handle));
            app.manage(Saving::default());
            Ok(())
        })
        .build()
}

/// The system's document picker.
pub async fn choose(window: WebviewWindow, name: String) -> Result<Option<NewFile>, SaveError> {
    let document: Option<Document> = window
        .state::<Documents>()
        .0
        .run_mobile_plugin_async("create", Create { name })
        .await
        .map_err(|_| SaveError::Refused)?;
    Ok(document.map(|Document { uri, fd }| {
        // SAFETY: a copy made for this side alone.
        let file = File::from(unsafe { OwnedFd::from_raw_fd(fd) });
        NewFile::new(file, move |keep| {
            let _ = window
                .state::<Documents>()
                .0
                .run_mobile_plugin::<Value>("close", Close { uri, keep });
            Ok(())
        })
    }))
}
