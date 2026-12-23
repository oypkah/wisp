//! Windows operating system adapters, RAII handle wrappers, and input hooks.

pub mod application_catalog;
pub mod application_icon;
pub mod child_control;
pub mod deferred_clipboard_text;
pub mod display_environment;
pub mod file_digest;
pub mod global_shortcuts;
pub mod https_client;
pub mod keyboard_selection_detector;
pub mod keyboard_state;
pub mod language_format;
pub mod local_time;
pub mod low_level_hook;
pub mod modal_loop;
pub mod mouse_cursor;
pub mod mouse_selection_detector;
pub mod native_window;
pub mod overlay_dismissal_watcher;
pub mod overlay_window;
pub mod shell_launcher;
pub mod startup_registration;
pub mod system_clipboard;
pub mod system_theme;
pub mod system_tray;
pub mod user_data;
pub mod user_locale;
