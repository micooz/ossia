use ossia_backend::{AppError, ErrorCode, Result, UiLanguage};
use tauri::{webview::WebviewWindowBuilder, Manager, Url, WebviewUrl, WindowEvent};

#[cfg(target_os = "macos")]
mod score_drop;

pub const LABEL: &str = "management";

// WebViews can navigate on a native image drop before any DOM listener runs.
fn management_navigation(url: &Url, dev_url: Option<&Url>) -> bool {
    if let Some(dev_url) = dev_url {
        return url == dev_url;
    }
    matches!(
        url.as_str(),
        "tauri://localhost/main.html"
            | "http://tauri.localhost/main.html"
            | "https://tauri.localhost/main.html"
    )
}

fn title(language: UiLanguage) -> &'static str {
    match language {
        UiLanguage::EnUs => "Ossia",
        UiLanguage::ZhCn => "Ossia",
    }
}

fn storage(error: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::StorageError, error.to_string())
}

pub fn create(
    app: &tauri::AppHandle,
    visible: bool,
    language: UiLanguage,
) -> Result<tauri::WebviewWindow> {
    let dev_url = app
        .config()
        .build
        .dev_url
        .clone()
        .filter(|_| tauri::is_dev());
    let mut builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("main.html".into()))
        .disable_drag_drop_handler()
        .on_navigation(move |url| management_navigation(url, dev_url.as_ref()))
        .title(title(language))
        .inner_size(1080.0, 720.0)
        .min_inner_size(860.0, 560.0)
        .center()
        .visible(visible)
        .focused(visible);
    #[cfg(target_os = "macos")]
    {
        // Let the first press start the next score drag after a drop in another app.
        builder = builder
            .accept_first_mouse(true)
            .title_bar_style(tauri::TitleBarStyle::Overlay)
            .hidden_title(true)
            .traffic_light_position(tauri::LogicalPosition::new(24.0, 26.0));
    }
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    {
        builder = builder.decorations(false);
    }
    let window = builder.build().map_err(storage)?;
    #[cfg(target_os = "macos")]
    score_drop::install(&window).map_err(storage)?;
    #[cfg(all(debug_assertions, any(target_os = "macos", target_os = "windows")))]
    {
        use tauri::menu::{Menu, MenuItem, Submenu};

        #[cfg(target_os = "macos")]
        let shortcut = "Cmd+Alt+I";
        #[cfg(target_os = "windows")]
        let shortcut = "Ctrl+Shift+I";
        let item = MenuItem::with_id(app, "devtools", "Developer Tools", true, Some(shortcut))
            .map_err(storage)?;
        let submenu = Submenu::with_items(app, "Developer", true, &[&item]).map_err(storage)?;
        #[cfg(target_os = "macos")]
        let menu = app
            .menu()
            .map(Ok)
            .unwrap_or_else(|| Menu::default(app))
            .map_err(storage)?;
        #[cfg(target_os = "windows")]
        let menu = Menu::new(app).map_err(storage)?;
        menu.append(&submenu).map_err(storage)?;
        #[cfg(target_os = "macos")]
        app.set_menu(menu).map_err(storage)?;
        #[cfg(target_os = "windows")]
        window.set_menu(menu).map_err(storage)?;

        let devtools_window = window.clone();
        window.on_menu_event(move |_, event| {
            if event.id().as_ref() == "devtools" && devtools_window.is_focused().unwrap_or(false) {
                devtools_window.open_devtools();
            }
        });
    }
    let handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = hide(&handle);
        }
    });
    #[cfg(target_os = "macos")]
    app.set_activation_policy(if visible {
        tauri::ActivationPolicy::Regular
    } else {
        tauri::ActivationPolicy::Accessory
    })
    .map_err(storage)?;
    Ok(window)
}

pub fn show(app: &tauri::AppHandle) -> Result<()> {
    let window = app
        .get_webview_window(LABEL)
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "management window is missing"))?;
    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Regular)
        .map_err(storage)?;
    window.show().map_err(storage)?;
    window.unminimize().map_err(storage)?;
    window.set_focus().map_err(storage)
}

pub fn hide(app: &tauri::AppHandle) -> Result<()> {
    let window = app
        .get_webview_window(LABEL)
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "management window is missing"))?;
    window.hide().map_err(storage)?;
    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Accessory)
        .map_err(storage)?;
    Ok(())
}

pub fn set_language(app: &tauri::AppHandle, language: UiLanguage) -> Result<()> {
    let window = app
        .get_webview_window(LABEL)
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "management window is missing"))?;
    window.set_title(title(language)).map_err(storage)
}

#[cfg(test)]
#[path = "../tests/window.rs"]
mod tests;
