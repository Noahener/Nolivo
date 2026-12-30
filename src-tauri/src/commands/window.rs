//! The window's own frame: its title bar theme and full screen.

#[cfg(desktop)]
use tauri::Theme;
use tauri::WebviewWindow;

/// `system` hands the title bar back to the operating system's setting.
// Phones have no title bar to color and are always full screen.
#[cfg(mobile)]
#[tauri::command]
pub fn set_window_theme(_window: WebviewWindow, _theme: String) -> Result<(), String> {
    Ok(())
}

#[cfg(mobile)]
#[tauri::command]
pub fn toggle_fullscreen(_window: WebviewWindow) -> Result<(), String> {
    Ok(())
}

#[cfg(desktop)]
#[tauri::command]
pub fn set_window_theme(window: WebviewWindow, theme: String) -> Result<(), String> {
    let theme = match theme.as_str() {
        "light" => Some(Theme::Light),
        "dark" => Some(Theme::Dark),
        _ => None,
    };
    window.set_theme(theme).map_err(|_| "window_error".into())
}

#[cfg(desktop)]
#[tauri::command]
pub fn toggle_fullscreen(window: WebviewWindow) -> Result<(), String> {
    let full = window.is_fullscreen().map_err(|_| "window_error")?;
    window
        .set_fullscreen(!full)
        .map_err(|_| "window_error".into())
}
