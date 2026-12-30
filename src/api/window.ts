// The window's own frame. Neither is worth an error message if it fails.
import { invoke } from "@tauri-apps/api/core";
import type { Theme } from "../lib/preferences";

export const setWindowTheme = (theme: Theme) => invoke<void>("set_window_theme", { theme });
export const toggleFullscreen = () => invoke<void>("toggle_fullscreen");
