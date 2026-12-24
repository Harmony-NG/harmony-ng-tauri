fn main() {
    // Listed commands need a permission in capabilities/, like a plugin's.
    let commands = tauri_build::AppManifest::new().commands(&[
        "hub_page",
        "hub_allow",
        "hub_discover",
        "hub_request",
        "hub_cancel",
        "hub_socket_open",
        "hub_socket_send",
        "hub_socket_close",
        "save_file_open",
        "save_file_write",
        "save_file_finish",
        "save_file_abort",
        "tray_follow",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(commands))
        .expect("the Tauri build script failed");
}
