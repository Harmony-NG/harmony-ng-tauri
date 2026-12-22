//! Links out of the app open in the user's browser: the window only ever shows the bundled app.

use tauri::plugin::Plugin;
use tauri::{AppHandle, Url, Wry};
use tauri_plugin_opener::OpenerExt;

/// Without its script, which would open the page's links by a command the page may not call.
pub fn plugin() -> impl Plugin<Wry> {
    tauri_plugin_opener::Builder::new()
        .open_js_links_on_click(false)
        .build()
}

/// The bundled app's address: `tauri://localhost`, or `http(s)://tauri.localhost` on Windows and
/// Android.
pub fn is_app_page(url: &Url) -> bool {
    if url.port().is_some() {
        return false;
    }
    match url.scheme() {
        "tauri" => url.host_str() == Some("localhost"),
        "http" | "https" => url.host_str() == Some("tauri.localhost"),
        _ => false,
    }
}

/// Web pages only: no other scheme may start a program.
pub fn open_outside(app: &AppHandle, url: &Url) {
    if matches!(url.scheme(), "http" | "https") {
        let (app, url) = (app.clone(), url.to_string());
        // On Android this waits for the main thread, which is the one that asks.
        tauri::async_runtime::spawn_blocking(move || {
            // Nothing to tell the user when the system has no browser.
            let _ = app.opener().open_url(url, None::<&str>);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_bundled_app_is_shown_in_the_window() {
        for (url, own) in [
            ("tauri://localhost/#/remote", true),
            ("http://tauri.localhost/", true),
            ("https://tauri.localhost/", true),
            ("tauri://elsewhere/", false),
            ("http://tauri.localhost:9999/", false),
            ("http://192.168.1.20:8089/index.html", false),
            ("https://tauri.localhost.example.com/", false),
            ("file:///etc/hosts", false),
        ] {
            assert_eq!(is_app_page(&Url::parse(url).unwrap()), own, "{url}");
        }
    }
}
