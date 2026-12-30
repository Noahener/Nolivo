//! The window's own frame: its title bar theme and full screen.

use tauri::{Theme, WebviewWindow};

/// `system` hands the title bar back to the operating system's setting.
#[tauri::command]
pub fn set_window_theme(window: WebviewWindow, theme: String) -> Result<(), String> {
    let theme = match theme.as_str() {
        "light" => Some(Theme::Light),
        "dark" => Some(Theme::Dark),
        _ => None,
    };
    window.set_theme(theme).map_err(|_| "window_error".into())
}

#[tauri::command]
pub fn toggle_fullscreen(window: WebviewWindow) -> Result<(), String> {
    let full = window.is_fullscreen().map_err(|_| "window_error")?;
    window
        .set_fullscreen(!full)
        .map_err(|_| "window_error".into())
}
