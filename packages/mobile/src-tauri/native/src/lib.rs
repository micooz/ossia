#![cfg(target_os = "ios")]

use tauri::{Runtime, plugin::TauriPlugin};

tauri::ios_plugin_binding!(init_plugin_ossia_native);

/// Register the iOS shell, library, camera and export bridge.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    tauri::plugin::Builder::new("ossia-native")
        .setup(|_, api| {
            api.register_ios_plugin(init_plugin_ossia_native)?;
            Ok(())
        })
        .build()
}
