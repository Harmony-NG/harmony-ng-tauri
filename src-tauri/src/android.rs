//! What Android needs from Java: the system's certificate check, and the multicast lock without
//! which it drops the answers of the Hubs. The Kotlin side is in gen/android.

use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::JObject;
use jni::EnvUnowned;
use serde_json::Value;
use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
use tauri::{AppHandle, Manager, Wry};

/// `MainActivity.initTls`, called before the app starts.
#[no_mangle]
extern "system" fn Java_com_harmony_hubcontrol_MainActivity_initTls<'local>(
    mut env: EnvUnowned<'local>,
    _activity: JObject<'local>,
    context: JObject<'local>,
) {
    env.with_env(|env| rustls_platform_verifier::android::init_with_env(env, context))
        .resolve::<ThrowRuntimeExAndDefault>();
}

struct Multicast(PluginHandle<Wry>);

impl Multicast {
    /// Waits for the main thread, so never call it from there. Without the lock, the search goes
    /// on: some phones let multicast through all the same.
    fn run(&self, command: &str) -> bool {
        self.0.run_mobile_plugin::<Value>(command, ()).is_ok()
    }
}

pub fn multicast_plugin() -> TauriPlugin<Wry> {
    Builder::new("multicast")
        .setup(|app, api| {
            let handle =
                api.register_android_plugin("com.harmony.hubcontrol", "MulticastPlugin")?;
            app.manage(Multicast(handle));
            Ok(())
        })
        .build()
}

/// Holds the multicast lock until dropped.
pub struct MulticastLock {
    app: AppHandle,
    held: bool,
}

impl MulticastLock {
    pub fn acquire(app: AppHandle) -> Self {
        let held = app.state::<Multicast>().run("acquire");
        Self { app, held }
    }
}

impl Drop for MulticastLock {
    fn drop(&mut self) {
        if self.held {
            self.app.state::<Multicast>().run("release");
        }
    }
}
