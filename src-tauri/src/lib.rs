//! The Harmony-NG web app (`app/ui` of the core repository) in a Tauri window. The web app is
//! bundled as the core builds it; `src/main.ts` runs before it and hands its requests to the Hub
//! over to [`hub`].

mod discovery;
mod hub;
mod links;

use tauri::webview::{DownloadEvent, NewWindowResponse, PageLoadEvent};
use tauri::{Manager, WebviewWindowBuilder};

const BRIDGE: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../dist/bridge.js"));

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(hub::Hubs::new().expect("no TLS verifier on this system"))
        .invoke_handler(tauri::generate_handler![
            hub::hub_allow,
            discovery::hub_discover,
            hub::hub_request,
            hub::hub_cancel,
            hub::hub_socket_open,
            hub::hub_socket_send,
            hub::hub_socket_close,
        ])
        .setup(|app| {
            let window = &app.config().app.windows[0];
            WebviewWindowBuilder::from_config(app, window)?
                .initialization_script(BRIDGE)
                .on_navigation(|url| {
                    let own = links::is_app_page(url);
                    if !own {
                        links::open_outside(url);
                    }
                    own
                })
                .on_new_window(|url, _| {
                    links::open_outside(&url);
                    NewWindowResponse::Deny
                })
                // The web app's own files, such as a backup, go to the Downloads folder.
                .on_download(|_, event| match event {
                    DownloadEvent::Requested { url, .. } => url.scheme() == "blob",
                    _ => true,
                })
                .on_page_load(|window, page| {
                    // A reloaded page has lost the ids of its requests and sockets.
                    if page.event() == PageLoadEvent::Started {
                        window.state::<hub::Hubs>().end_all();
                    }
                })
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("the app could not start");
}
