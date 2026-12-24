//! The Harmony-NG web app (`app/ui` of the core repository) in a Tauri window. The web app is
//! bundled as the core builds it; `src/main.ts` runs before it and hands its requests to the Hub
//! over to [`hub`].

#[cfg(target_os = "android")]
mod android;
mod discovery;
mod hub;
mod links;
mod save_file;
#[cfg(desktop)]
mod tray;

use tauri::webview::NewWindowResponse;
use tauri::WebviewWindowBuilder;

const BRIDGE: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../dist/bridge.js"));

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(links::plugin())
        .plugin(save_file::plugin());
    #[cfg(target_os = "android")]
    let builder = builder.plugin(android::multicast_plugin());
    #[cfg(desktop)]
    let builder = builder.plugin(tray::plugin());
    builder
        .manage(hub::Hubs::new().expect("no TLS verifier on this system"))
        .invoke_handler(tauri::generate_handler![
            hub::hub_page,
            hub::hub_allow,
            discovery::hub_discover,
            hub::hub_request,
            hub::hub_cancel,
            hub::hub_socket_open,
            hub::hub_socket_send,
            hub::hub_socket_close,
            save_file::save_file_open,
            save_file::save_file_write,
            save_file::save_file_finish,
            save_file::save_file_abort,
            #[cfg(desktop)]
            tray::tray_follow,
        ])
        .setup(|app| {
            let window = &app.config().app.windows[0];
            let (from_link, from_new_window) = (app.handle().clone(), app.handle().clone());
            WebviewWindowBuilder::from_config(app, window)?
                .initialization_script(BRIDGE)
                .on_navigation(move |url| {
                    let own = links::is_app_page(url);
                    if !own {
                        links::open_outside(&from_link, url);
                    }
                    own
                })
                .on_new_window(move |url, _| {
                    links::open_outside(&from_new_window, &url);
                    NewWindowResponse::Deny
                })
                // The web app's own files, such as a backup, go through `save_file` instead.
                .on_download(|_, _| false)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("the app could not start");
}
